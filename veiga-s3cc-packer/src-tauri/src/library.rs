use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use sims3_core::dbpf::DBPF;
use tauri::{AppHandle, Manager};

const TYPE_SIME: u32 = 0x04F88964;
const TYPE_SIMO: u32 = 0x025ED6F4;
const TYPE_FAMD: u32 = 0x062853A8;
const TYPE_LDES: u32 = 0xD063545B;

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

fn sims3_root(app: &AppHandle) -> Result<PathBuf, String> {
    let documents = app
        .path()
        .document_dir()
        .map_err(|e| format!("Could not resolve Documents folder: {e}"))?;
    Ok(documents.join("Electronic Arts").join("The Sims 3"))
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

fn utf16_strings(data: &[u8]) -> Vec<String> {
    let mut values = Vec::new();
    let mut offset = 0usize;
    while offset + 4 <= data.len() {
        if let Some((value, end)) = read_utf16_counted(data, offset) {
            let trimmed = value.trim();
            if trimmed.len() >= 2 {
                values.push(trimmed.to_string());
            }
            offset = end;
        } else {
            offset += 1;
        }
    }
    values
}

fn simple_name(value: &str) -> bool {
    let trimmed = value.trim();
    (1..=48).contains(&trimmed.chars().count())
        && trimmed.chars().any(char::is_alphabetic)
        && !trimmed.chars().any(|c| matches!(c, '/' | '\\' | ':' | ',' | '='))
        && !trimmed.starts_with("Sims3.")
}

fn sim_name(package: &DBPF<'_>, fallback: &str) -> String {
    let Some(entry) = package.files.iter().find(|entry| entry.resource_type == TYPE_SIME) else {
        return fallback.to_string();
    };
    let strings = utf16_strings(entry.data())
        .into_iter()
        .filter(|value| simple_name(value))
        .collect::<Vec<_>>();
    if strings.len() >= 2 {
        format!("{} {}", strings[0], strings[1])
    } else {
        strings.first().cloned().unwrap_or_else(|| fallback.to_string())
    }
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

fn lot_data(package: &DBPF<'_>) -> (Option<u32>, Option<u32>, Option<String>, Option<String>) {
    let Some(entry) = package.files.iter().find(|entry| entry.resource_type == TYPE_LDES) else {
        return (None, None, None, None);
    };
    let data = entry.data();
    let width = read_u32(data, 0x36).filter(|value| (1..=64).contains(value));
    let height = read_u32(data, 0x3A).filter(|value| (1..=64).contains(value));
    let lot_type_raw = read_u32(data, 0x52);
    let subtype_raw = read_u32(data, 0x56);
    let lot_type = match lot_type_raw {
        Some(0) => Some("residential".to_string()),
        Some(1) => Some("community".to_string()),
        _ => None,
    };
    // Only expose subtype values that have been validated against real TS3 data.
    let subtype = match subtype_raw {
        Some(34) if lot_type.as_deref() == Some("community") => Some("hangout".to_string()),
        _ => None,
    };
    (width, height, lot_type, subtype)
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

fn read_library_file(path: &Path, forced_sim: bool) -> Option<LibraryItem> {
    let metadata = fs::metadata(path).ok()?;
    let bytes = fs::read(path).ok()?;
    let package = DBPF::new(&bytes).ok()?;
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
        return None;
    };

    let stem = file_stem(path);
    let hh_name = household_name(&package);
    let name = match kind {
        "sim" => sim_name(&package, &stem),
        "household" | "householdLot" => hh_name.clone().unwrap_or(stem.clone()),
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

    Some(LibraryItem {
        id: path.display().to_string(),
        kind: kind.to_string(),
        name,
        file_name: path.file_name()?.to_string_lossy().to_string(),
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
    })
}

fn scan_dir_files(dir: &Path, extension: &str, forced_sim: bool, out: &mut Vec<LibraryItem>) {
    let Ok(read_dir) = fs::read_dir(dir) else { return; };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let matches_extension = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.eq_ignore_ascii_case(extension))
            .unwrap_or(false);
        if !matches_extension {
            continue;
        }
        if let Some(item) = read_library_file(&path, forced_sim) {
            out.push(item);
        }
    }
}

#[tauri::command]
pub fn scan_library(app: AppHandle) -> Result<LibraryScanResult, String> {
    let root = sims3_root(&app)?;
    let mut items = Vec::new();
    scan_dir_files(&root.join("SavedSims"), "sim", true, &mut items);
    scan_dir_files(&root.join("Library"), "package", false, &mut items);
    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(LibraryScanResult { items })
}

fn parse_save_meta(meta_path: &Path) -> Option<(String, String, u64)> {
    let bytes = fs::read(meta_path).ok()?;
    let package = DBPF::new(&bytes).ok()?;
    let entry = package.files.iter().find(|entry| entry.resource_type == 0x628A788F)?;
    let data = entry.data();
    let (world, next) = read_utf16_counted(data, 4)?;
    let (household, next) = read_utf16_counted(data, next)?;
    let snapshot_instance = read_u64(data, next + 4)?;
    Some((world, household, snapshot_instance))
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
pub fn scan_save_games(app: AppHandle) -> Result<SaveGameScanResult, String> {
    let saves = sims3_root(&app)?.join("Saves");
    let mut items = Vec::new();
    if let Ok(read_dir) = fs::read_dir(saves) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            let lower = path.file_name().map(|v| v.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !(lower.ends_with(".sims3") || lower.ends_with(".sims3.backup")) {
                continue;
            }
            if let Some(item) = read_save_game(&path) {
                items.push(item);
            }
        }
    }
    items.sort_by(|a, b| b.modified_at.cmp(&a.modified_at).then_with(|| a.name.cmp(&b.name)));
    Ok(SaveGameScanResult { items })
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
