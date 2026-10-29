use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use sims3_core::dbpf::DBPF;
use tauri::{AppHandle, Manager};
use crate::scan_diagnostics::ScanDiagnostics;

const TYPE_SIME: u32 = 0x04F88964;
const TYPE_SIMO: u32 = 0x025ED6F4;
const TYPE_FAMD: u32 = 0x062853A8;
const TYPE_LDES: u32 = 0xD063545B;
const TYPE_MANIFEST: u32 = 0x73E93EEB;

const SIM_THUMBS: [u32; 3] = [0x0580A2CD, 0x0580A2CE, 0x0580A2CF];
const HOUSEHOLD_THUMBS: [u32; 3] = [0x6B6D837D, 0x6B6D837E, 0x6B6D837F];
const LOT_THUMBS: [u32; 3] = [0xD84E7FC5, 0xD84E7FC6, 0xD84E7FC7];

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub file_name: String,
    pub path: String,
    pub thumbnail_base64: Option<String>,
    pub created_at: Option<u64>,
    pub modified_at: Option<u64>,
    pub gender: Option<String>,
    pub age: Option<String>,
    pub species: Option<String>,
    pub household_name: Option<String>,
    pub sim_count: Option<usize>,
    pub lot_width: Option<u32>,
    pub lot_height: Option<u32>,
    pub lot_type: Option<String>,
    pub lot_subtype: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryScanResult {
    pub items: Vec<LibraryItem>,
    pub diagnostics: ScanDiagnostics,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SaveGameItem {
    pub id: String,
    pub name: String,
    pub path: String,
    pub is_backup: bool,
    pub world_name: Option<String>,
    pub household_name: Option<String>,
    pub thumbnail_base64: Option<String>,
    pub modified_at: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveGameScanResult {
    pub items: Vec<SaveGameItem>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StandardInputResult {
    pub path: String,
    pub kind: String,
}

fn unix_seconds(value: Result<SystemTime, std::io::Error>) -> Option<u64> {
    value
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs())
}

fn sims3_root(app: &AppHandle, root_hint: Option<&str>) -> Result<PathBuf, String> {
    crate::game_paths::resolve_root(app, root_hint)
}

fn is_png(data: &[u8]) -> bool {
    data.len() >= 8 && &data[..8] == b"\x89PNG\r\n\x1a\n"
}

fn best_thumbnail(package: &DBPF<'_>, types: &[u32], instance: Option<u64>) -> Option<String> {
    package
        .files
        .iter()
        .filter(|entry| types.contains(&entry.resource_type))
        .filter(|entry| instance.map(|wanted| wanted == entry.instance).unwrap_or(true))
        .filter_map(|entry| {
            let data = entry.data();
            is_png(data).then_some(data)
        })
        .max_by_key(|data| data.len())
        .map(|data| STANDARD.encode(data))
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(offset..offset + 2)?.try_into().ok()?))
}

fn read_i32(data: &[u8], offset: usize) -> Option<i32> {
    Some(i32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?))
}

fn read_u64(data: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(data.get(offset..offset + 8)?.try_into().ok()?))
}

fn read_utf16_counted(data: &[u8], offset: usize) -> Option<(String, usize)> {
    let count = read_i32(data, offset)?;
    if !(1..=4096).contains(&count) {
        return None;
    }
    let count = count as usize;
    let start = offset + 4;
    let end = start.checked_add(count.checked_mul(2)?)?;
    let bytes = data.get(start..end)?;
    let mut units = Vec::with_capacity(count);
    for chunk in bytes.chunks_exact(2) {
        let unit = u16::from_le_bytes([chunk[0], chunk[1]]);
        if unit < 0x20 && !matches!(unit, 0x09 | 0x0A | 0x0D) {
            return None;
        }
        units.push(unit);
    }
    Some((String::from_utf16(&units).ok()?, end))
}

fn simple_name(value: &str) -> bool {
    let trimmed = value.trim();
    (1..=48).contains(&trimmed.chars().count())
        && trimmed.chars().any(char::is_alphabetic)
        && !trimmed.chars().any(|c| matches!(c, '/' | '\\' | ':' | ',' | '='))
        && !trimmed.starts_with("Sims3.")
}

fn saved_sim_display_name(value: &str) -> Option<String> {
    let mut raw = value.trim();
    if raw.to_ascii_lowercase().ends_with(".sim") {
        raw = &raw[..raw.len() - 4];
    }

    let display = raw
        .replace('_', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    simple_name(&display).then_some(display)
}

pub(crate) fn sime_export_name(data: &[u8]) -> Option<String> {
    // SIME starts with WORD version, WORD TGI count, 16 bytes per TGI,
    // WORD unknown, then DWORD FileNameOffset. Read only that documented
    // pointer instead of scanning arbitrary binary bytes for UTF-16 strings.
    let version = read_u16(data, 0)?;
    if !(1..=0x20).contains(&version) {
        return None;
    }

    let tgi_count = read_u16(data, 2)? as usize;
    if tgi_count > 4096 {
        return None;
    }

    let after_tgis = 4usize.checked_add(tgi_count.checked_mul(16)?)?;
    let file_name_offset_pos = after_tgis.checked_add(2)?;
    let file_name_offset = read_u32(data, file_name_offset_pos)? as usize;

    if file_name_offset < file_name_offset_pos.checked_add(4)? || file_name_offset >= data.len() {
        return None;
    }

    let (value, _) = read_utf16_counted(data, file_name_offset)?;
    saved_sim_display_name(&value)
}

fn sim_name(package: &DBPF<'_>, fallback: &str) -> String {
    let fallback_name = saved_sim_display_name(fallback).unwrap_or_else(|| fallback.to_string());
    let Some(entry) = package.files.iter().find(|entry| entry.resource_type == TYPE_SIME) else {
        return fallback_name;
    };

    sime_export_name(entry.data()).unwrap_or(fallback_name)
}

fn household_name(package: &DBPF<'_>) -> Option<String> {
    let entry = package.files.iter().find(|entry| entry.resource_type == TYPE_FAMD)?;
    let (value, _) = read_utf16_counted(entry.data(), 0x10)?;
    simple_name(&value).then_some(value)
}

fn household_member_count(package: &DBPF<'_>) -> Option<usize> {
    let entry = package.files.iter().find(|entry| entry.resource_type == TYPE_FAMD)?;
    // The exported FAMD record stores the member count after the household-name block.
    // This offset was validated against the supplied household package; keep a strict
    // sanity range so unknown FAMD variants are left blank instead of misreported.
    read_u32(entry.data(), 0x3D)
        .filter(|value| (1..=24).contains(value))
        .map(|value| value as usize)
}

fn parse_simo_demographics(package: &DBPF<'_>) -> (Option<String>, Option<String>, Option<String>) {
    let Some(entry) = package.files.iter().find(|entry| entry.resource_type == TYPE_SIMO) else {
        return (None, None, None);
    };
    let data = entry.data();
    let Some(version) = read_u32(data, 0) else {
        return (None, None, None);
    };
    let mut offset = 8usize;

    if version >= 0x09 {
        if version >= 0x10 {
            let Some(count) = read_i32(data, offset) else { return (None, None, None); };
            if !(0..=4096).contains(&count) {
                return (None, None, None);
            }
            offset += 4;
            for _ in 0..count {
                offset = match offset.checked_add(1) { Some(v) => v, None => return (None, None, None) };
                let Some(chars) = read_i32(data, offset) else { return (None, None, None); };
                if !(0..=1_000_000).contains(&chars) {
                    return (None, None, None);
                }
                offset += 4;
                offset = match offset.checked_add(chars as usize * 2) { Some(v) => v, None => return (None, None, None) };
                if offset > data.len() {
                    return (None, None, None);
                }
            }
        } else {
            let Some(count) = read_i32(data, offset) else { return (None, None, None); };
            if !(0..=4096).contains(&count) {
                return (None, None, None);
            }
            offset += 4 + count as usize * 4;
        }
    }

    if version >= 0x0E {
        offset += 8;
    }
    offset += 12;
    if version >= 0x09 {
        offset += 4;
    }

    let Some(age_raw) = read_u32(data, offset) else { return (None, None, None); };
    let Some(gender_raw) = read_u32(data, offset + 4) else { return (None, None, None); };
    let Some(species_raw) = read_u32(data, offset + 8) else { return (None, None, None); };

    let age = match age_raw & 0x7F {
        0x01 => Some("baby"),
        0x02 => Some("toddler"),
        0x04 => Some("child"),
        0x08 => Some("teen"),
        0x10 => Some("youngAdult"),
        0x20 => Some("adult"),
        0x40 => Some("elder"),
        _ => None,
    }
    .map(str::to_string);
    let gender = match (gender_raw & 0x3000) >> 12 {
        1 => Some("male"),
        2 => Some("female"),
        _ => None,
    }
    .map(str::to_string);
    let species = match (species_raw & 0xCF00) >> 8 {
        1 => Some("human"),
        2 => Some("horse"),
        3 => Some("cat"),
        4 => Some("dog"),
        5 => Some("littleDog"),
        _ => None,
    }
    .map(str::to_string);

    (gender, age, species)
}

fn lot_name_candidate(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let char_count = trimmed.chars().count();
    if !(2..=64).contains(&char_count) || !trimmed.chars().any(char::is_alphabetic) {
        return None;
    }
    if trimmed
        .chars()
        .any(|ch| ch.is_control() || matches!(ch, '\u{FFFE}' | '\u{FFFF}'))
    {
        return None;
    }

    // Very short non-ASCII sequences are commonly false positives produced by
    // interpreting numeric LDES fields as a UTF-16 length. Keep short readable
    // ASCII names (for example "Gym"), while longer Unicode lot names remain valid.
    if char_count < 5 && !trimmed.is_ascii() {
        return None;
    }

    let lower = trimmed.to_lowercase();
    if [
        "http://",
        "https://",
        "/description:",
        "/lotaddress:",
        "/lotname:",
        "/housename:",
        "catalogobjects/",
        "cas/store/",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
    {
        return None;
    }

    // Internal export identifiers normally use underscore-separated technical
    // names. They are not the in-game display name.
    if trimmed.contains('_') && !trimmed.contains(' ') {
        return None;
    }

    Some(trimmed.to_string())
}

fn skip_utf16_counted(data: &[u8], offset: usize) -> Option<usize> {
    let count = read_i32(data, offset)?;
    if !(0..=4096).contains(&count) {
        return None;
    }
    let byte_len = (count as usize).checked_mul(2)?;
    offset.checked_add(4)?.checked_add(byte_len).filter(|end| *end <= data.len())
}

fn ldes_layout(data: &[u8]) -> Option<(usize, usize)> {
    // Library LDES begins with a variable-length technical/export name at 0x1A.
    // The fixed lot metadata that follows is therefore relative to the end of
    // that string, not to absolute file offsets.
    let base = skip_utf16_counted(data, 0x1A)?;
    let name_offset = base.checked_add(0x38)?;
    if name_offset > data.len() {
        return None;
    }

    // The lot type block follows exactly three counted UTF-16 fields:
    // display name, description and address.
    let mut tail = name_offset;
    for _ in 0..3 {
        tail = skip_utf16_counted(data, tail)?;
    }
    Some((base, tail))
}

fn lot_name_from_ldes(data: &[u8]) -> Option<String> {
    let (base, _) = ldes_layout(data)?;
    let name_offset = base.checked_add(0x38)?;
    let (value, _) = read_utf16_counted(data, name_offset)?;
    lot_name_candidate(&value)
}

fn xml_text_value(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let raw = if trimmed.starts_with("<![CDATA[") && trimmed.ends_with("]]>") {
        &trimmed[9..trimmed.len().saturating_sub(3)]
    } else {
        trimmed
    };
    let decoded = raw
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'");
    let decoded = decoded.trim();
    (!decoded.is_empty()).then_some(decoded.to_string())
}

fn manifest_element_text(xml: &str, tag: &str) -> Option<String> {
    let opening = format!("<{tag}>");
    let closing = format!("</{tag}>");
    let start = xml.find(&opening)?.checked_add(opening.len())?;
    let end = start.checked_add(xml.get(start..)?.find(&closing)?)?;
    xml_text_value(xml.get(start..end)?)
}

fn manifest_localized_name_for_language(xml: &str, language: &str) -> Option<String> {
    let opening = format!("<localizedname language=\"{language}\">");
    let closing = "</localizedname>";
    let start = xml.find(&opening)?.checked_add(opening.len())?;
    let end = start.checked_add(xml.get(start..)?.find(closing)?)?;
    xml_text_value(xml.get(start..end)?)
}

fn manifest_language_candidates(ui_lang: &str) -> &'static [&'static str] {
    match ui_lang.to_ascii_lowercase().as_str() {
        "pt" | "pt-br" => &["pt-br", "pt-pt", "en-us"],
        "es" | "es-es" => &["es-es", "es-mx", "en-us"],
        _ => &["en-us"],
    }
}

fn manifest_localized_name_data(data: &[u8], ui_lang: &str) -> Option<String> {
    let xml = std::str::from_utf8(data).ok()?;
    for language in manifest_language_candidates(ui_lang) {
        if let Some(name) = manifest_localized_name_for_language(xml, language) {
            return Some(name);
        }
    }
    manifest_element_text(xml, "packagetitle")
}

fn manifest_localized_name(package: &DBPF<'_>, ui_lang: &str) -> Option<String> {
    package
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_MANIFEST)
        .find_map(|entry| manifest_localized_name_data(entry.data(), ui_lang))
}

fn lot_name(package: &DBPF<'_>, fallback: &str, ui_lang: &str) -> String {
    package
        .files
        .iter()
        .find(|entry| entry.resource_type == TYPE_LDES)
        .and_then(|entry| lot_name_from_ldes(entry.data()))
        .or_else(|| manifest_localized_name(package, ui_lang))
        .unwrap_or_else(|| fallback.to_string())
}

fn lot_data_from_ldes(
    data: &[u8],
) -> (Option<u32>, Option<u32>, Option<String>, Option<String>) {
    let Some((base, tail)) = ldes_layout(data) else {
        return (None, None, None, None);
    };

    let width = base
        .checked_add(0x18)
        .and_then(|offset| read_u32(data, offset))
        .filter(|value| (1..=64).contains(value));
    let height = base
        .checked_add(0x1C)
        .and_then(|offset| read_u32(data, offset))
        .filter(|value| (1..=64).contains(value));

    let lot_type_raw = read_u32(data, tail);
    let subtype_raw = tail.checked_add(4).and_then(|offset| read_u32(data, offset));
    let lot_type = match lot_type_raw {
        Some(0) => Some("residential".to_string()),
        Some(1) => Some("community".to_string()),
        _ => None,
    };

    // Only expose subtype values whose user-facing label is already validated.
    // The raw subtype is still parsed structurally so type detection does not
    // depend on where the variable-length strings happened to end.
    let subtype = match subtype_raw {
        Some(34) if lot_type.as_deref() == Some("community") => Some("hangout".to_string()),
        _ => None,
    };

    (width, height, lot_type, subtype)
}

fn lot_data(package: &DBPF<'_>) -> (Option<u32>, Option<u32>, Option<String>, Option<String>) {
    let Some(entry) = package.files.iter().find(|entry| entry.resource_type == TYPE_LDES) else {
        return (None, None, None, None);
    };
    lot_data_from_ldes(entry.data())
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

fn checked_read_library_file(path: &Path, forced_sim: bool, ui_lang: &str) -> Result<Option<LibraryItem>, String> {
    let metadata = fs::metadata(path).map_err(|e| format!("Metadata read failed: {e}"))?;
    let bytes = fs::read(path).map_err(|e| format!("File read failed: {e}"))?;
    let package = DBPF::new(&bytes).map_err(|e| format!("Invalid DBPF: {e:?}"))?;
    let types = package.files.iter().map(|entry| entry.resource_type).collect::<Vec<_>>();
    let has_sim = forced_sim || types.iter().any(|value| *value == TYPE_SIME || SIM_THUMBS.contains(value));
    let has_household = types.iter().any(|value| *value == TYPE_FAMD || HOUSEHOLD_THUMBS.contains(value));
    let has_lot = types.iter().any(|value| *value == TYPE_LDES || LOT_THUMBS.contains(value));

    let kind = if has_household && has_lot {
        "householdLot"
    } else if has_household {
        "household"
    } else if has_lot {
        "lot"
    } else if has_sim {
        "sim"
    } else {
        // Valid DBPF without Library, household, lot or SavedSim resources.
        return Ok(None);
    };

    let stem = file_stem(path);
    let hh_name = household_name(&package);
    let name = match kind {
        "sim" => sim_name(&package, &stem),
        "household" | "householdLot" => hh_name
            .clone()
            .or_else(|| manifest_localized_name(&package, ui_lang))
            .unwrap_or(stem.clone()),
        "lot" => lot_name(&package, &stem, ui_lang),
        _ => stem.clone(),
    };
    let thumbnail_types: &[u32] = match kind {
        "sim" => &SIM_THUMBS,
        "household" | "householdLot" => &HOUSEHOLD_THUMBS,
        _ => &LOT_THUMBS,
    };
    let thumbnail_base64 = best_thumbnail(&package, thumbnail_types, None);
    let (gender, age, species) = if kind == "sim" {
        parse_simo_demographics(&package)
    } else {
        (None, None, None)
    };
    let sim_count = if matches!(kind, "household" | "householdLot") {
        household_member_count(&package)
    } else {
        None
    };
    let (lot_width, lot_height, lot_type, lot_subtype) = if matches!(kind, "lot" | "householdLot") {
        lot_data(&package)
    } else {
        (None, None, None, None)
    };

    Ok(Some(LibraryItem {
        id: path.display().to_string(),
        kind: kind.to_string(),
        name,
        file_name: path.file_name().ok_or_else(|| "Missing filename".to_string())?.to_string_lossy().to_string(),
        path: path.display().to_string(),
        thumbnail_base64,
        created_at: unix_seconds(metadata.created()),
        modified_at: unix_seconds(metadata.modified()),
        gender,
        age,
        species,
        household_name: hh_name,
        sim_count,
        lot_width,
        lot_height,
        lot_type,
        lot_subtype,
    }))
}

// Compatibility helper for existing on-disk parser tests.
#[cfg(test)]
fn read_library_file(path: &Path, forced_sim: bool, ui_lang: &str) -> Option<LibraryItem> {
    checked_read_library_file(path, forced_sim, ui_lang).ok().flatten()
}

fn scan_dir_files(
    dir: &Path,
    extension: &str,
    forced_sim: bool,
    ui_lang: &str,
    out: &mut Vec<LibraryItem>,
    diagnostics: &mut ScanDiagnostics,
) -> Result<(), String> {
    let read_dir = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            diagnostics.error("library", dir, format!("Directory read failed: {error}"));
            return Ok(());
        }
    };
    for entry in read_dir {
        let entry = match entry {
            Ok(value) => value,
            Err(error) => {
                diagnostics.error("library", dir, format!("Directory entry failed: {error}"));
                continue;
            }
        };
        let path = entry.path();
        let matches_extension = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.eq_ignore_ascii_case(extension))
            .unwrap_or(false);
        if !matches_extension {
            continue;
        }
        // Follow symlinks as the earlier path.is_file() reader did, while
        // reporting broken links and inaccessible candidate files explicitly.
        match fs::metadata(&path) {
            Ok(kind) if kind.is_file() => (),
            Ok(_) => continue,
            Err(error) => {
                diagnostics.error("library", &path, format!("File metadata failed: {error}"));
                continue;
            }
        };
        diagnostics.scanned();
        match checked_read_library_file(&path, forced_sim, ui_lang) {
            Ok(Some(item)) => out.push(item),
            Ok(None) => (), // Valid package that is not a Library item.
            Err(error) => diagnostics.error("library", &path, error),
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn scan_library(
    app: AppHandle,
    lang: String,
    root_hint: Option<String>,
) -> Result<LibraryScanResult, String> {
    let root = sims3_root(&app, root_hint.as_deref())?;
    // Reading and decompressing multiple large TS3 packages must not block
    // Tauri's main thread while the Library spinner is displayed.
    tauri::async_runtime::spawn_blocking(move || -> Result<LibraryScanResult, String> {
        let mut items = Vec::new();
        let mut diagnostics = ScanDiagnostics::default();
        scan_dir_files(&root.join("SavedSims"), "sim", true, &lang, &mut items, &mut diagnostics)?;
        scan_dir_files(&root.join("Library"), "package", false, &lang, &mut items, &mut diagnostics)?;
        items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Ok(LibraryScanResult { items, diagnostics })
    })
    .await
    .map_err(|e| format!("Library scan failed: {e}"))?
}

fn parse_save_meta_data(data: &[u8]) -> Option<(String, String, u64)> {
    let (world, next) = read_utf16_counted(data, 4)?;
    let (household, next) = read_utf16_counted(data, next)?;

    // Meta.data stores a third counted UTF-16 field here: the household bio.
    // It may be empty. The snapshot instance comes after the entire bio, not
    // immediately after its 4-byte length prefix.
    let snapshot_offset = skip_utf16_counted(data, next)?;
    let snapshot_instance = read_u64(data, snapshot_offset)?;
    Some((world, household, snapshot_instance))
}

fn parse_save_meta(meta_path: &Path) -> Option<(String, String, u64)> {
    let bytes = fs::read(meta_path).ok()?;
    let package = DBPF::new(&bytes).ok()?;
    let entry = package.files.iter().find(|entry| entry.resource_type == 0x628A788F)?;
    parse_save_meta_data(entry.data())
}

fn save_thumbnail(save_dir: &Path, world_name: &str, snapshot_instance: u64) -> Option<String> {
    let mut preferred = Vec::new();
    let mut fallback = Vec::new();
    let read_dir = fs::read_dir(save_dir).ok()?;
    for entry in read_dir.flatten() {
        let path = entry.path();
        let is_nhd = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.eq_ignore_ascii_case("nhd"))
            .unwrap_or(false);
        if !is_nhd {
            continue;
        }
        let file_name = path.file_name()?.to_string_lossy().to_lowercase();
        if file_name.starts_with(&world_name.to_lowercase()) {
            preferred.push(path);
        } else {
            fallback.push(path);
        }
    }
    preferred.extend(fallback);
    for path in preferred {
        let Ok(bytes) = fs::read(&path) else { continue; };
        let Ok(package) = DBPF::new(&bytes) else { continue; };
        if let Some(value) = best_thumbnail(&package, &HOUSEHOLD_THUMBS, Some(snapshot_instance)) {
            return Some(value);
        }
    }
    None
}

fn save_display_name(path: &Path) -> (String, bool) {
    let raw = path.file_name().map(|v| v.to_string_lossy().to_string()).unwrap_or_default();
    let lower = raw.to_lowercase();
    if lower.ends_with(".sims3.backup") {
        (raw[..raw.len().saturating_sub(".sims3.backup".len())].to_string(), true)
    } else if lower.ends_with(".sims3") {
        (raw[..raw.len().saturating_sub(".sims3".len())].to_string(), false)
    } else {
        (raw, false)
    }
}

fn read_save_game(path: &Path) -> Option<SaveGameItem> {
    if !path.is_dir() {
        return None;
    }
    let (base_name, is_backup) = save_display_name(path);
    if base_name.is_empty() {
        return None;
    }
    let meta = parse_save_meta(&path.join("Meta.data"));
    let (world_name, household_name, thumbnail_base64) = match meta {
        Some((world, household, instance)) => {
            let thumb = save_thumbnail(path, &world, instance);
            (Some(world), Some(household), thumb)
        }
        None => (None, None, None),
    };
    let name = if is_backup { format!("{base_name} — Backup") } else { base_name };
    let modified_at = fs::metadata(path).ok().and_then(|m| unix_seconds(m.modified()));
    Some(SaveGameItem {
        id: path.display().to_string(),
        name,
        path: path.display().to_string(),
        is_backup,
        world_name,
        household_name,
        thumbnail_base64,
        modified_at,
    })
}

#[tauri::command]
pub async fn scan_save_games(
    app: AppHandle,
    root_hint: Option<String>,
) -> Result<SaveGameScanResult, String> {
    let saves = sims3_root(&app, root_hint.as_deref())?.join("Saves");
    tauri::async_runtime::spawn_blocking(move || {
        let mut items = Vec::new();
        let read_dir = match fs::read_dir(&saves) {
            Ok(entries) => Some(entries),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("Cannot read {}: {error}", saves.display())),
        };
        if let Some(read_dir) = read_dir {
            for entry in read_dir.flatten() {
                let path = entry.path();
                let lower = path.file_name()
                    .map(|v| v.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if !(lower.ends_with(".sims3") || lower.ends_with(".sims3.backup")) {
                    continue;
                }
                if let Some(item) = read_save_game(&path) {
                    items.push(item);
                }
            }
        }
        items.sort_by(|a, b| b.modified_at.cmp(&a.modified_at).then_with(|| a.name.cmp(&b.name)));
        Ok::<SaveGameScanResult, String>(SaveGameScanResult { items })
    })
    .await
    .map_err(|e| format!("Save Game scan failed: {e}"))?
}

#[tauri::command]
pub fn validate_standard_input(path: String) -> Result<StandardInputResult, String> {
    let input = PathBuf::from(&path);
    if input.is_file() {
        let lower = input.file_name().map(|v| v.to_string_lossy().to_lowercase()).unwrap_or_default();
        if lower.ends_with(".sim") || lower.ends_with(".package") || lower.ends_with(".sims3pack") {
            return Ok(StandardInputResult { path, kind: "file".to_string() });
        }
        return Err("Select a .sim, .package or .sims3pack file, or a valid .sims3/.sims3.backup save folder.".to_string());
    }
    if input.is_dir() {
        let lower = input.file_name().map(|v| v.to_string_lossy().to_lowercase()).unwrap_or_default();
        if lower.ends_with(".sims3") || lower.ends_with(".sims3.backup") {
            let has_nhd = fs::read_dir(&input)
                .ok()
                .map(|entries| {
                    entries.flatten().any(|entry| {
                        entry
                            .path()
                            .extension()
                            .and_then(|value| value.to_str())
                            .map(|value| value.eq_ignore_ascii_case("nhd"))
                            .unwrap_or(false)
                    })
                })
                .unwrap_or(false);
            if input.join("Meta.data").is_file() && has_nhd {
                return Ok(StandardInputResult { path, kind: "save".to_string() });
            }
            return Err("This folder is not a valid The Sims 3 save.".to_string());
        }

        let mut compatible_paths = Vec::new();
        if let Ok(entries) = fs::read_dir(&input) {
            for entry in entries.flatten() {
                let candidate = entry.path();
                if !candidate.is_file() {
                    continue;
                }
                let lower = candidate
                    .file_name()
                    .map(|value| value.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if lower.ends_with(".sim") || lower.ends_with(".package") || lower.ends_with(".sims3pack") {
                    compatible_paths.push(candidate);
                    if compatible_paths.len() > 1 {
                        break;
                    }
                }
            }
        }
        if compatible_paths.len() > 1 {
            return Err("This folder contains more than one compatible file. Only one file can be read at a time.".to_string());
        }
        if let Some(single) = compatible_paths.first() {
            return Ok(StandardInputResult {
                path: single.display().to_string(),
                kind: "file".to_string(),
            });
        }
    }
    Err("Unsupported input.".to_string())
}


#[cfg(test)]
mod tests {
    use super::{
        lot_data_from_ldes, lot_name_from_ldes, manifest_localized_name_data, parse_save_meta_data,
        saved_sim_display_name, sime_export_name,
    };

    use super::{read_library_file, read_save_game, scan_dir_files, TYPE_LDES, TYPE_SIME};
    use crate::scan_diagnostics::ScanDiagnostics;
    use sims3_pack::dbpf::{Package as WritablePackage, ResourceEntry as WritableEntry};
    use std::fs::{self, OpenOptions};
    use std::io::{Seek, SeekFrom, Write};
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    // Real DBPF files generated in a temporary directory: exercise the same
    // on-disk parser that reads SavedSims, Library and Meta.data at runtime.
    fn stage5_fixture(label: &str) -> PathBuf {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir()
            .join(format!("veiga_beta2_stage5_{}_{}_{}", label, std::process::id(), nonce));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_stage5_dbpf(path: &Path, entries: &[(u32, u64, &[u8])]) {
        let mut package = WritablePackage::new(path, false).unwrap();
        let mut file = OpenOptions::new().read(true).write(true).open(path).unwrap();
        file.seek(SeekFrom::Start(96)).unwrap();
        for (resource_type, instance, bytes) in entries {
            let offset = file.stream_position().unwrap() as u32;
            file.write_all(bytes).unwrap();
            package.entries.push(WritableEntry {
                type_id: *resource_type,
                group: 0,
                id1: (*instance >> 32) as u32,
                id2: *instance as u32,
                instance: *instance,
                chunk_offset: offset,
                file_size: bytes.len() as u32,
                mem_size: bytes.len() as u32,
                compressed: 0,
                unknown2: 0,
            });
        }
        package.index_position = file.stream_position().unwrap() as u32;
        drop(file);
        package.write_index_and_header().unwrap();
    }

    #[test]
    fn stage5_library_scans_real_dbpf_sims_and_lots_and_skips_invalid_files() {
        let root = stage5_fixture("library");
        let saved_sims = root.join("SavedSims");
        let library = root.join("Library");
        fs::create_dir_all(&saved_sims).unwrap();
        fs::create_dir_all(&library).unwrap();
        let sim_file = saved_sims.join("João_Silva.sim");
        let sim_data = fake_sime("João_Silva", 32);
        write_stage5_dbpf(&sim_file, &[(TYPE_SIME, 0x123, &sim_data)]);
        let lot_file = library.join("Maison_Soleil.package");
        let lot_data = fake_ldes("", "Maison Soleil", "Desc", "", 20, 15, 1, 0);
        write_stage5_dbpf(&lot_file, &[(TYPE_LDES, 0x456, &lot_data)]);
        fs::write(saved_sims.join("Broken.sim"), b"INVALID DBPF").unwrap();
        fs::write(library.join("Broken.package"), b"INVALID DBPF").unwrap();
        fs::write(library.join("Not_Library.txt"), b"ignore").unwrap();

        let mut found = Vec::new();
        let mut diagnostics = ScanDiagnostics::default();
        scan_dir_files(&saved_sims, "sim", true, "pt", &mut found, &mut diagnostics).unwrap();
        scan_dir_files(&library, "package", false, "fr", &mut found, &mut diagnostics).unwrap();
        assert_eq!(found.len(), 2, "invalid DBPF must not become fake Library items");
        assert_eq!(diagnostics.scanned_files, 4);
        assert_eq!(diagnostics.failed_files, 2, "both corrupted files must be reported");
        assert_eq!(diagnostics.issues.len(), 2);
        assert!(diagnostics.issues.iter().any(|x| x.path.ends_with("Broken.sim") && x.reason.contains("DBPF")));
        assert!(diagnostics.issues.iter().any(|x| x.path.ends_with("Broken.package") && x.reason.contains("DBPF")));
        let sim = found.iter().find(|item| item.kind == "sim").unwrap();
        assert_eq!(sim.file_name, "João_Silva.sim");
        assert!(sim.name.contains("João"));
        let lot = found.iter().find(|item| item.kind == "lot").unwrap();
        assert_eq!(lot.name, "Maison Soleil");
        assert_eq!(lot.lot_width, Some(20));
        assert_eq!(lot.lot_height, Some(15));
        assert!(read_library_file(&library.join("Broken.package"), false, "fr").is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stage5_save_games_parse_actual_meta_dbpf_and_survive_missing_metadata() {
        let root = stage5_fixture("saves");
        let saves = root.join("Saves");
        let save = saves.join("São Paulo.sims3");
        let backup = saves.join("São Paulo.sims3.backup");
        fs::create_dir_all(&save).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let metadata = fake_save_meta("Sunset Valley", "Família Silva", "Casa", 0x77);
        write_stage5_dbpf(&save.join("Meta.data"), &[(0x628A788F, 0x123, &metadata)]);
        fs::write(backup.join("Meta.data"), b"truncated").unwrap();

        let item = read_save_game(&save).unwrap();
        assert_eq!(item.name, "São Paulo");
        assert!(!item.is_backup);
        assert_eq!(item.world_name.as_deref(), Some("Sunset Valley"));
        assert_eq!(item.household_name.as_deref(), Some("Família Silva"));
        let backup_item = read_save_game(&backup).unwrap();
        assert!(backup_item.is_backup);
        assert!(backup_item.name.contains("Backup"));
        assert!(backup_item.world_name.is_none(), "corrupt Meta.data must not panic");
        assert!(read_save_game(&save.join("Meta.data")).is_none());
        fs::remove_dir_all(root).unwrap();
    }


    fn fake_sime(export_name: &str, file_name_offset: usize) -> Vec<u8> {
        let encoded = export_name.encode_utf16().collect::<Vec<_>>();
        let mut data = vec![0u8; file_name_offset];

        data[0..2].copy_from_slice(&4u16.to_le_bytes());
        data[2..4].copy_from_slice(&0u16.to_le_bytes());
        data[4..6].copy_from_slice(&0u16.to_le_bytes());
        data[6..10].copy_from_slice(&(file_name_offset as u32).to_le_bytes());

        data.extend_from_slice(&(encoded.len() as i32).to_le_bytes());
        for unit in encoded {
            data.extend_from_slice(&unit.to_le_bytes());
        }
        data
    }

    fn append_counted_utf16(data: &mut Vec<u8>, value: &str) {
        let encoded = value.encode_utf16().collect::<Vec<_>>();
        data.extend_from_slice(&(encoded.len() as i32).to_le_bytes());
        for unit in encoded {
            data.extend_from_slice(&unit.to_le_bytes());
        }
    }

    fn fake_ldes(
        technical_name: &str,
        display_name: &str,
        description: &str,
        address: &str,
        width: u32,
        height: u32,
        lot_type: u32,
        subtype: u32,
    ) -> Vec<u8> {
        let mut data = vec![0u8; 0x1A];
        append_counted_utf16(&mut data, technical_name);
        let base = data.len();

        data.resize(base + 0x38, 0);
        data[base + 0x18..base + 0x1C].copy_from_slice(&width.to_le_bytes());
        data[base + 0x1C..base + 0x20].copy_from_slice(&height.to_le_bytes());

        append_counted_utf16(&mut data, display_name);
        append_counted_utf16(&mut data, description);
        append_counted_utf16(&mut data, address);
        data.extend_from_slice(&lot_type.to_le_bytes());
        data.extend_from_slice(&subtype.to_le_bytes());
        data
    }

    #[test]
    fn ldes_display_name_uses_structured_name_field() {
        let data = fake_ldes(
            "",
            "Buckstar Bakery",
            "A neighborhood hangout.",
            "",
            20,
            15,
            1,
            34,
        );
        assert_eq!(lot_name_from_ldes(&data).as_deref(), Some("Buckstar Bakery"));
    }

    #[test]
    fn ldes_variable_technical_name_keeps_metadata_aligned() {
        let data = fake_ldes(
            "Com_Venue_Firestation_30x40",
            "",
            "",
            "357 4th Avenue",
            30,
            40,
            1,
            23,
        );
        let (width, height, lot_type, subtype) = lot_data_from_ldes(&data);
        assert_eq!((width, height), (Some(30), Some(40)));
        assert_eq!(lot_type.as_deref(), Some("community"));
        assert_eq!(subtype, None);
    }

    #[test]
    fn ldes_residential_type_is_read_after_strings() {
        let data = fake_ldes(
            "",
            "Gallery flat - 1 bed, 1 bath",
            "Four-floor apartment building.",
            "55 Boulder Ledge",
            40,
            40,
            0,
            0,
        );
        let (width, height, lot_type, subtype) = lot_data_from_ldes(&data);
        assert_eq!((width, height), (Some(40), Some(40)));
        assert_eq!(lot_type.as_deref(), Some("residential"));
        assert_eq!(subtype, None);
    }

    #[test]
    fn ldes_hangout_subtype_is_read_from_structured_tail() {
        let data = fake_ldes("", "Buckstar Bakery", "", "", 20, 15, 1, 34);
        let (_, _, lot_type, subtype) = lot_data_from_ldes(&data);
        assert_eq!(lot_type.as_deref(), Some("community"));
        assert_eq!(subtype.as_deref(), Some("hangout"));
    }

    #[test]
    fn ldes_unicode_display_name_is_preserved() {
        let data = fake_ldes(
            "",
            "Пекарня \"Радость сладкоежки\"",
            "",
            "",
            10,
            10,
            1,
            34,
        );
        assert_eq!(
            lot_name_from_ldes(&data).as_deref(),
            Some("Пекарня \"Радость сладкоежки\"")
        );
    }

    #[test]
    fn ldes_localization_key_does_not_fall_through_to_description_or_address() {
        let data = fake_ldes(
            "",
            "Store/CatalogObjects/Name:CasinoVenue_batch38",
            "A readable description that must not become the lot name.",
            "123 Example Road",
            60,
            60,
            1,
            22,
        );
        assert_eq!(lot_name_from_ldes(&data), None);
    }

    #[test]
    fn store_manifest_name_follows_interface_language() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<manifest>
  <packagetitle>Tiny Prodigies Early Learning Center</packagetitle>
  <localizednames>
    <localizedname language="en-us"><![CDATA[Tiny Prodigies Early Learning Center]]></localizedname>
    <localizedname language="pt-br"><![CDATA[Centro Pré-escolar Pequenos Prodígios]]></localizedname>
    <localizedname language="es-es"><![CDATA[Centro de Aprendizaje Precoz para Pequeños Prodigios]]></localizedname>
  </localizednames>
</manifest>"#.as_bytes();

        assert_eq!(
            manifest_localized_name_data(xml, "pt").as_deref(),
            Some("Centro Pré-escolar Pequenos Prodígios")
        );
        assert_eq!(
            manifest_localized_name_data(xml, "es").as_deref(),
            Some("Centro de Aprendizaje Precoz para Pequeños Prodigios")
        );
        assert_eq!(
            manifest_localized_name_data(xml, "en").as_deref(),
            Some("Tiny Prodigies Early Learning Center")
        );
    }

    #[test]
    fn store_manifest_name_falls_back_to_package_title() {
        let xml = br#"<manifest><packagetitle>Fallback Store Lot</packagetitle></manifest>"#;
        assert_eq!(
            manifest_localized_name_data(xml, "pt").as_deref(),
            Some("Fallback Store Lot")
        );
    }

    #[test]
    fn store_manifest_with_empty_localized_names_uses_package_title() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<manifest version="3" packagetype="lot" packagesubtype="0x00000000" paidcontent="false">
  <packagetitle>Sirinda Modern</packagetitle>
  <packagedesc>Sirinda Modern house by Autaki TSR</packagedesc>
  <localizednames/>
  <localizeddescriptions/>
</manifest>"#;

        for lang in ["en", "pt", "es"] {
            assert_eq!(
                manifest_localized_name_data(xml, lang).as_deref(),
                Some("Sirinda Modern")
            );
        }
    }

    fn fake_save_meta(world: &str, household: &str, bio: &str, snapshot_instance: u64) -> Vec<u8> {
        let mut data = 3u32.to_le_bytes().to_vec();
        append_counted_utf16(&mut data, world);
        append_counted_utf16(&mut data, household);
        append_counted_utf16(&mut data, bio);
        data.extend_from_slice(&snapshot_instance.to_le_bytes());
        data
    }

    #[test]
    fn save_meta_snapshot_follows_non_empty_household_bio() {
        let data = fake_save_meta(
            "AppaloosaPlains",
            "Schmidt",
            "Benjamin: faz-tudo de dia, solteiro cobiçado de noite.",
            0x75,
        );
        let (world, household, snapshot) = parse_save_meta_data(&data).unwrap();
        assert_eq!(world, "AppaloosaPlains");
        assert_eq!(household, "Schmidt");
        assert_eq!(snapshot, 0x75);
    }

    #[test]
    fn save_meta_snapshot_follows_empty_household_bio() {
        let data = fake_save_meta("Starlight Shores", "Veiga", "", 0x81);
        let (world, household, snapshot) = parse_save_meta_data(&data).unwrap();
        assert_eq!(world, "Starlight Shores");
        assert_eq!(household, "Veiga");
        assert_eq!(snapshot, 0x81);
    }

    #[test]
    fn saved_sim_filename_becomes_readable_display_name() {
        assert_eq!(
            saved_sim_display_name("Joshua_Bachelor.sim").as_deref(),
            Some("Joshua Bachelor")
        );
        assert_eq!(
            saved_sim_display_name("Snowshoe").as_deref(),
            Some("Snowshoe")
        );
    }

    #[test]
    fn sime_name_uses_documented_file_name_offset() {
        let mut data = fake_sime("Joshua_Bachelor", 32);

        // A valid-looking counted UTF-16 sequence before FileNameOffset used to
        // fool the byte-by-byte scanner. The structured parser must ignore it.
        data[12..16].copy_from_slice(&2i32.to_le_bytes());
        data[16..18].copy_from_slice(&0x523Bu16.to_le_bytes());
        data[18..20].copy_from_slice(&0x523Bu16.to_le_bytes());

        assert_eq!(sime_export_name(&data).as_deref(), Some("Joshua Bachelor"));
    }

    #[test]
    fn structured_unicode_names_are_preserved() {
        let data = fake_sime("雪猫", 24);
        assert_eq!(sime_export_name(&data).as_deref(), Some("雪猫"));
    }

    #[test]
    fn invalid_sime_offset_is_rejected() {
        let mut data = fake_sime("Joshua_Bachelor", 24);
        data[6..10].copy_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
        assert_eq!(sime_export_name(&data), None);
    }
}
