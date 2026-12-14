#![allow(dead_code, unused_variables)]

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::convert::TryInto;
use std::fs::{create_dir_all, File, OpenOptions};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use memmap::Mmap;
use num_traits::ToPrimitive;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sims3_core::dbpf::filetypes::{resource_is_png, ResourceType};
use sims3_core::dbpf::{DBPFEntry, DBPF};
use sims3_core::sims3pack_resolver::resolve_input;
use sims3_pack::dbpf::{Package as WritablePackage, ResourceEntry as WritableEntry};
use sims3_pack::ts3pack::{read_packaged_payload, read_sims3pack};
use sims3_pack::manifest::parse_manifest;
use tauri::{AppHandle, Emitter, Manager};
use walkdir::WalkDir;
use zip::write::FileOptions;

use crate::merge_manifest::{is_manifest_tgi, read_from_dbpf, MergeManifest};

const TYPE_CASP: u32 = 0x034AEECB;
const TYPE_FACE: u32 = 0x0358B08A;
const TYPE_SKINTONE: u32 = 0x0354796A;
const TYPE_SIMO: u32 = 0x025ED6F4;
const TYPE_SIME: u32 = 0x04F88964;
const TYPE_FAMD: u32 = 0x062853A8;
const TYPE_REFS: u32 = 0x05ED1226;
const TYPE_INV: u32 = 0xB4DD716B;
const TYPE_OBJN: u32 = 0x4D1A5589;
const TYPE_OBJS: u32 = 0x06B981ED;
const TYPE_CPRX: u32 = 0x04AC5D93;
const TYPE_CTTL: u32 = 0x04B30669;
const TYPE_CWAT: u32 = 0x060B390C;
const TYPE_CCFP: u32 = 0x0A36F07A;
const TYPE_PATTERN: u32 = 0xD4D9FBE5;
const TYPE_XML: u32 = 0x0333406C;
const TYPE_THUM_SMALL: u32 = 0x626F60CC;
const TYPE_THUM_MED: u32 = 0x626F60CD;
const TYPE_THUM_LARGE: u32 = 0x626F60CE;
const TYPE_IMG: u32 = 0x00B2D882;
const TYPE_IMAG_JPG: u32 = 0x2F7D0002;
const TYPE_IMAG_PNG: u32 = 0x2F7D0004;
const TYPE_IMAG_TGA: u32 = 0x2F7D0006;
const TYPE_GEOM: u32 = 0x015A1849;
const TYPE_VPXY: u32 = 0x736884F1;
const TYPE_MODL: u32 = 0x01661233;
const TYPE_KEY: u32 = 0x0166038C;
const TYPE_MLOD: u32 = 0x01D10F34;
const TYPE_MTST: u32 = 0x02019972;
const TYPE_BONE: u32 = 0x00AE6C67;
const TYPE_TXTC: u32 = 0x033A1435;
const TYPE_BOND: u32 = 0x0355E0A6;
const TYPE_BBLN: u32 = 0x062C8204;
const TYPE_BGEO: u32 = 0x067CAA11;
const TYPE_STBL: u32 = 0x220557DA;
const TYPE_FBLN: u32 = 0xB52F5055;
const TYPE_OBJD: u32 = 0x319E4F1D;
const TYPE_OBJK: u32 = 0x02DC343F;
const TYPE_RSLT: u32 = 0xD3044521;
const TYPE_FTPT: u32 = 0xD382BF57;
const TYPE_LITE: u32 = 0x03B4C61D;
const TYPE_RIG: u32 = 0x8EAF13DE;
const TYPE_ICON: u32 = 0x2E75C765;
const TYPE_CWAL: u32 = 0x515CA4CD;
const TYPE_CFEN: u32 = 0x0418FE2A;
const TYPE_CFND: u32 = 0x316C78F2;
const TYPE_CFIR: u32 = 0x04F3CC01;
const TYPE_CRAL: u32 = 0x04C58103;
const TYPE_CSTR: u32 = 0x049CA4CD;
const TYPE_CTPT: u32 = 0x04ED4BB2;
const TYPE_CWST: u32 = 0x9151E6BC;
const TYPE_CRST: u32 = 0x91EDBD3E;
const TYPE_CRMT: u32 = 0xF1EDBD86;

/// Resource types that can seed a referenced-CC key from a save game or
/// household: CAS parts, patterns, objects and build-mode catalog entries.
/// A save whose only CC is a pattern or a wall/fence/stair catalog entry
/// must not look like it references no custom content at all.
fn is_save_seed_type(resource_type: u32) -> bool {
    matches!(
        resource_type,
        TYPE_CASP
            | TYPE_FACE
            | TYPE_SKINTONE
            | TYPE_PATTERN
            | TYPE_OBJD
            | TYPE_CWAL
            | TYPE_CFEN
            | TYPE_CFND
            | TYPE_CFIR
            | TYPE_CRAL
            | TYPE_CSTR
            | TYPE_CTPT
            | TYPE_CWST
            | TYPE_CRST
            | TYPE_CRMT
            | TYPE_CPRX
            | TYPE_CTTL
            | TYPE_CWAT
            | TYPE_CCFP
    )
}



fn default_scan_resource_type() -> String {
    "all".to_string()
}

fn default_manifest_language() -> String {
    "en".to_string()
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ResourceItem {
    pub label: String,
    pub key: String,
    pub kind: String,
    pub details: String,
    #[serde(default)]
    pub usage_label: Option<String>,
    #[serde(default)]
    pub content_categories: Vec<String>,
}




#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ExportSelectionPayload {
    pub package_path: String,
    pub destination_folder: String,
    pub selected_keys: Vec<String>,
    pub include_thumbnails: bool,
    pub enable_compression: bool,
    pub create_clone_package: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ResourceKeyParts {
    resource_type: u32,
    resource_group: u32,
    instance: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SavedSimManifestKey {
    dependency_index: usize,
    key: String,
}

struct SimReader;

struct HouseholdReader;

struct SaveGameReader;

static OFFICIAL_GAME_RESOURCE_KEYS: OnceLock<(PathBuf, HashSet<String>)> = OnceLock::new();
#[cfg(not(test))]
static DETECTED_SIMS3_INSTALL_ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum UsageContext {
    Sim {
        sim_id: u64,
        sim_name: String,
        household_id: Option<u64>,
        household_name: Option<String>,
        is_npc: bool,
    },
    HouseholdObjects {
        household_id: u64,
        household_name: String,
        lot_id: Option<u64>,
        lot_name: Option<String>,
    },
    CommunityLot {
        lot_id: u64,
        lot_name: String,
        world_id: Option<u64>,
        world_name: Option<String>,
    },
    ResidentialLot {
        lot_id: u64,
        lot_name: String,
        world_id: Option<u64>,
        world_name: Option<String>,
    },
    World {
        world_id: Option<u64>,
        world_name: String,
    },
    Unresolved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UsageReference {
    key: String,
    context: UsageContext,
}

#[derive(Debug, Clone)]
struct InputUsageData {
    all_keys: HashSet<String>,
    usage: Vec<UsageReference>,
}

#[derive(Debug, Clone)]
struct SavedSimCandidate {
    found: FoundPackage,
    all_keys: HashSet<String>,
    matched_keys: HashSet<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FoundPackage {
    pub id: String,
    pub name: String,
    pub path: String,
    pub container_path: String,
    pub source_type: String,
    pub output_mode: String,
    pub output_rel_dir: String,
    pub output_file_name: String,
    pub selected_keys: Vec<String>,
    pub preview_key: Option<String>,
    pub details: String,
    #[serde(default)]
    pub usage_label: Option<String>,
    #[serde(default)]
    pub content_categories: Vec<String>,
    #[serde(default)]
    pub preserve_selected_keys: bool,
}

#[derive(Debug, Clone)]
struct DetectedCandidate {
    found: FoundPackage,
    logical_identities: Vec<String>,
    content_fingerprint: Option<String>,
}

#[derive(Debug, Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct VerifyStats {
    pub referenced_keys: usize,
    pub matched_keys: usize,
    pub missing_keys: Vec<String>,
    pub found_items: usize,
    pub suppressed_candidates: usize,
    pub sim_contexts: usize,
    pub household_contexts: usize,
    pub lot_contexts: usize,
    pub world_contexts: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyResult {
    pub items: Vec<FoundPackage>,
    pub stats: VerifyStats,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyPayload {
    pub input_file: String,
    pub mods_folder: Option<String>,
    pub downloads_folder: Option<String>,
    pub dcbackup_folder: Option<String>,
    pub dccache_folder: Option<String>,
    pub downloads_enabled: bool,
    pub dcbackup_enabled: bool,
    pub dccache_enabled: bool,
    #[serde(default)]
    pub organize_by_usage: bool,
    #[serde(default = "default_manifest_language")]
    pub language: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPayload {
    pub selected_items: Vec<FoundPackage>,
    pub input_file: String,
    pub dest_folder: String,
    #[serde(default)]
    pub include_input_file: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundPreviewPayload {
    pub item: FoundPackage,
    #[serde(default)]
    pub root_hint: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FoundPreviewResult {
    pub id: String,
    pub name: String,
    pub path: String,
    pub thumb_base64: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ProgressPayload {
    progress: u8,
    message: String,
    // Running package count during a scan (0/0 when not counting), shown like
    // S3CC Manager ("1,562 / 1,562").
    processed: usize,
    total: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sims3SourcesResult {
    pub root_folder: Option<String>,
    pub downloads_folder: Option<String>,
    pub dcbackup_folder: Option<String>,
    pub dccache_folder: Option<String>,
    pub downloads_available: bool,
    pub dcbackup_available: bool,
    pub dccache_available: bool,
    pub message: Option<String>,
}

/// Set by the progress popup's "Cancel operation" button (same pattern as
/// the Splitter's cancel_package_operation). Long operations poll it and
/// bail out with OPERATION_CANCELLED, which the UI treats as a user
/// cancellation rather than an error.
static CANCEL_REQUESTED: AtomicBool = AtomicBool::new(false);
const OPERATION_CANCELLED: &str = "OPERATION_CANCELLED";

fn check_cancelled() -> Result<(), String> {
    if CANCEL_REQUESTED.load(Ordering::Acquire) {
        Err(OPERATION_CANCELLED.to_string())
    } else {
        Ok(())
    }
}

fn reset_cancel_requested() {
    CANCEL_REQUESTED.store(false, Ordering::Release);
}

#[tauri::command]
pub fn cancel_operation() -> Result<(), String> {
    CANCEL_REQUESTED.store(true, Ordering::Release);
    Ok(())
}

fn open_package(path: &str) -> Result<Mmap, String> {
    let file = File::open(path).map_err(|e| format!("Não foi possível abrir o arquivo: {e}"))?;
    let length = file
        .metadata()
        .map_err(|e| format!("Não foi possível obter o tamanho do arquivo: {e}"))?
        .len();
    if std::mem::size_of::<usize>() < 8 && length > usize::MAX as u64 {
        return Err(format!(
            "Este processo de 32 bits não consegue mapear um package de {} bytes. Use a versão x64.",
            length
        ));
    }
    let mmap = unsafe { Mmap::map(&file) }.map_err(|e| {
        if std::mem::size_of::<usize>() < 8 && length > 512 * 1024 * 1024 {
            format!(
                "Não foi possível mapear o package de {} bytes em processo de 32 bits: {}. Use a versão x64.",
                length, e
            )
        } else {
            format!("Não foi possível mapear o arquivo: {e}")
        }
    })?;

    if mmap.len() < 4 {
        return Err("Arquivo inválido: muito pequeno para ser um package DBPF.".to_string());
    }

    if &mmap[0..4] != b"DBPF" {
        return Err("Arquivo inválido: não é um package DBPF válido.".to_string());
    }

    Ok(mmap)
}

fn parse_package(mmap: &Mmap) -> Result<DBPF<'_>, String> {
    DBPF::new(&mmap[..]).map_err(|e| format!("Package inválido: {e:?}"))
}

/// Memory-maps a DBPF container instead of copying it into the heap.
/// Verification usually needs only the header and index of each package
/// (and DCCache .dbc files can be very large), so the OS reads just the pages
/// that are actually touched. Callers parse the package once with DBPF::new;
/// this only checks the magic so the index is not parsed twice.
fn read_dbpf_bytes(path: &str) -> Result<Mmap, String> {
    let file =
        File::open(path).map_err(|e| format!("Could not read DBPF container {path}: {e}"))?;
    let len = file
        .metadata()
        .map_err(|e| format!("Could not read DBPF container {path}: {e}"))?
        .len();
    if len < 4 {
        return Err(format!("Invalid DBPF container: {path}"));
    }
    // SAFETY: read-only map; the Packer never writes to its source packages.
    let bytes = unsafe { Mmap::map(&file) }
        .map_err(|e| format!("Could not read DBPF container {path}: {e}"))?;
    if &bytes[..4] != b"DBPF" {
        return Err(format!("Invalid DBPF container: {path}"));
    }
    Ok(bytes)
}

/// Test helper: tests delete their temporary folders right after reading a
/// package, which Windows refuses while the file is still memory-mapped.
#[cfg(test)]
fn read_dbpf_bytes_copy(path: &str) -> Result<Vec<u8>, String> {
    read_dbpf_bytes(path).map(|bytes| bytes.to_vec())
}

/// Files below `folder` whose extension is one of `extensions` (any case),
/// in WalkDir order, so parallel scans keep the original result order.
fn collect_scan_files(folder: &str, extensions: &[&str]) -> Vec<PathBuf> {
    WalkDir::new(folder)
        .into_iter()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_file())
        .filter(|entry| {
            entry
                .path()
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| extensions.iter().any(|wanted| ext.eq_ignore_ascii_case(wanted)))
                .unwrap_or(false)
        })
        .map(|entry| entry.into_path())
        .collect()
}

/// Scans many containers on all CPU cores. Each file gets its own result
/// buffers, which are appended afterwards in file order: the output is the
/// same as the former sequential loop (scanners only push results).
fn scan_files_parallel<F>(
    files: Vec<PathBuf>,
    results: &mut Vec<DetectedCandidate>,
    mut saved_sim_candidates: Option<&mut Vec<SavedSimCandidate>>,
    scan: F,
) where
    F: Fn(&Path, &mut Vec<DetectedCandidate>, Option<&mut Vec<SavedSimCandidate>>) + Sync,
{
    use rayon::prelude::*;
    let want_saved = saved_sim_candidates.is_some();
    let per_file: Vec<(Vec<DetectedCandidate>, Vec<SavedSimCandidate>)> = files
        .par_iter()
        .map(|path| {
            let mut found = Vec::new();
            let mut saved = Vec::new();
            if check_cancelled().is_ok() {
                scan(path, &mut found, if want_saved { Some(&mut saved) } else { None });
            }
            (found, saved)
        })
        .collect();
    for (found, saved) in per_file {
        results.extend(found);
        if let Some(target) = saved_sim_candidates.as_deref_mut() {
            target.extend(saved);
        }
    }
}

/// Same parallel scan, but reports a running package count (processed/total)
/// across sources so the UI can show "X / Y" like S3CC Manager. Emission is
/// throttled to avoid flooding the event channel from the worker threads.
fn scan_files_parallel_counted<F>(
    files: Vec<PathBuf>,
    results: &mut Vec<DetectedCandidate>,
    app: &AppHandle,
    processed: &std::sync::atomic::AtomicUsize,
    total: usize,
    message: &str,
    scan: F,
) where
    F: Fn(&Path, &mut Vec<DetectedCandidate>, Option<&mut Vec<SavedSimCandidate>>) + Sync,
{
    use rayon::prelude::*;
    use std::sync::atomic::Ordering;
    let per_file: Vec<Vec<DetectedCandidate>> = files
        .par_iter()
        .map(|path| {
            let mut found = Vec::new();
            if check_cancelled().is_err() {
                return found;
            }
            scan(path, &mut found, None);
            let done = processed.fetch_add(1, Ordering::Relaxed) + 1;
            if done % 16 == 0 || done == total {
                emit_scan_progress(app, done, total, message);
            }
            found
        })
        .collect();
    for found in per_file {
        results.extend(found);
    }
}

fn kind_from_type(resource_type: u32) -> &'static str {
    match resource_type {
        TYPE_CASP => "CASP",
        TYPE_FACE => "FACE",
        TYPE_SKINTONE => "SkinTone",
        TYPE_PATTERN => "Pattern",
        TYPE_XML => "XML",
        TYPE_THUM_SMALL | TYPE_THUM_MED | TYPE_THUM_LARGE => "THUM",
        TYPE_IMG => "IMG",
        TYPE_IMAG_JPG | TYPE_IMAG_PNG | TYPE_IMAG_TGA => "IMAG",
        TYPE_GEOM => "GEOM",
        TYPE_VPXY => "VPXY",
        TYPE_MODL => "MODL",
        TYPE_KEY => "KEY",
        TYPE_MLOD => "MLOD",
        TYPE_MTST => "MTST",
        TYPE_BONE => "BONE",
        TYPE_TXTC => "TXTC",
        TYPE_BOND => "BOND",
        TYPE_BBLN => "BBLN",
        TYPE_BGEO => "BGEO",
        TYPE_FBLN => "FBLN",
        TYPE_OBJD => "OBJD",
        TYPE_OBJK => "OBJK",
        TYPE_RSLT => "RSLT",
        TYPE_FTPT => "FTPT",
        TYPE_LITE => "LITE",
        TYPE_RIG => "RIG",
        TYPE_ICON => "ICON",
        TYPE_CWAL => "CWAL",
        TYPE_CFEN => "CFEN",
        TYPE_CFND => "CFND",
        TYPE_CFIR => "CFIR",
        TYPE_CRAL => "CRAL",
        TYPE_CSTR => "CSTR",
        TYPE_CTPT => "CTPT",
        TYPE_CWST => "CWST",
        TYPE_CRST => "CRST",
        TYPE_CRMT => "CRMT",
        TYPE_CPRX => "CPRX",
        TYPE_CTTL => "CTTL",
        TYPE_CWAT => "CWAT",
        TYPE_CCFP => "CCFP",
        _ => "Resource",
    }
}

fn extension_from_type(resource_type: u32) -> &'static str {
    match resource_type {
        TYPE_CASP => "casp",
        TYPE_FACE => "face",
        TYPE_SKINTONE => "skintone",
        TYPE_PATTERN => "pattern",
        TYPE_XML => "xmlbin",
        TYPE_THUM_SMALL | TYPE_THUM_MED | TYPE_THUM_LARGE => "thum",
        TYPE_IMG => "img",
        TYPE_IMAG_JPG => "jpg",
        TYPE_IMAG_PNG => "png",
        TYPE_IMAG_TGA => "tga",
        TYPE_GEOM => "geom",
        TYPE_VPXY => "vpxy",
        TYPE_MODL => "modl",
        TYPE_KEY => "key",
        TYPE_MLOD => "mlod",
        TYPE_MTST => "mtst",
        TYPE_BONE => "bone",
        TYPE_TXTC => "txtc",
        TYPE_BOND => "bond",
        TYPE_BBLN => "bbln",
        TYPE_BGEO => "bgeo",
        TYPE_FBLN => "fbln",
        TYPE_OBJD => "object",
        TYPE_OBJK => "objkey",
        TYPE_RSLT => "slot",
        TYPE_FTPT => "footprint",
        TYPE_LITE => "light",
        TYPE_RIG => "grannyrig",
        TYPE_ICON => "png",
        TYPE_CWAL => "cwal",
        TYPE_CFEN => "cfen",
        TYPE_CFND => "cfnd",
        TYPE_CFIR => "cfir",
        TYPE_CRAL => "cral",
        TYPE_CSTR => "cstr",
        TYPE_CTPT => "ctpt",
        TYPE_CWST => "cwst",
        TYPE_CRST => "crst",
        TYPE_CRMT => "crmt",
        TYPE_CPRX => "cprx",
        TYPE_CTTL => "cttl",
        TYPE_CWAT => "cwat",
        TYPE_CCFP => "ccfp",
        _ => "bin",
    }
}

fn key_string(entry: &DBPFEntry<'_>) -> String {
    format!(
        "0x{:08X}-0x{:08X}-0x{:016X}",
        entry.resource_type, entry.resource_group, entry.instance
    )
}

fn key_string_from_parts(parts: ResourceKeyParts) -> String {
    format!(
        "0x{:08X}-0x{:08X}-0x{:016X}",
        parts.resource_type, parts.resource_group, parts.instance
    )
}

fn key_string_from_writable(entry: &WritableEntry) -> String {
    format!(
        "0x{:08X}-0x{:08X}-0x{:016X}",
        entry.type_id, entry.group, entry.instance
    )
}

fn parse_key(key: &str) -> Result<ResourceKeyParts, String> {
    let key = first_compound_key(key);
    let mut pieces = key.split('-');
    let resource_type = u32::from_str_radix(
        pieces
            .next()
            .ok_or("Missing type")?
            .trim_start_matches("0x"),
        16,
    )
    .map_err(|e| e.to_string())?;
    let resource_group = u32::from_str_radix(
        pieces
            .next()
            .ok_or("Missing group")?
            .trim_start_matches("0x"),
        16,
    )
    .map_err(|e| e.to_string())?;
    let instance = u64::from_str_radix(
        pieces
            .next()
            .ok_or("Missing instance")?
            .trim_start_matches("0x"),
        16,
    )
    .map_err(|e| e.to_string())?;
    Ok(ResourceKeyParts {
        resource_type,
        resource_group,
        instance,
    })
}


fn first_compound_key(key: &str) -> &str {
    key.split("||").next().unwrap_or(key)
}

fn expand_compound_keys(keys: &HashSet<String>) -> HashSet<String> {
    let mut expanded = HashSet::new();
    for key in keys {
        for part in key.split("||") {
            let trimmed = part.trim();
            if !trimmed.is_empty() {
                expanded.insert(trimmed.to_string());
            }
        }
    }
    expanded
}

fn normalized_tone_name(name: &str) -> String {
    let re = Regex::new(r"(?i)_custom_\d+$").unwrap();
    re.replace(name.trim(), "").to_string()
}

/// Body hair is recognised by the CASP ClothingType (0x27..=0x2E, the
/// s3pi BodyTypes), never by words in the file name.
fn is_bodyhair_casp(entry: &DBPFEntry<'_>) -> bool {
    casp_parse_core_fields(entry.data())
        .map(|(clothing, _, _)| matches!(clothing, 0x00000027..=0x0000002E))
        .unwrap_or(false)
}

fn normalized_bodyhair_name(name: &str) -> String {
    let s = name.trim();

    let patterns = [
        r"(?i)(?:[_\-\s]?)(?:armhair|bellyhair|chestbellyhair|chesthair|leghair|lowerback|upperback|fullback)(?:[_\-\s]?\d+)?$",
        r"(?i)(?:[_\-\s]?)(?:arms[_\-\s]?hair|belly[_\-\s]?hair|chest[_\-\s]?hair|legs[_\-\s]?calves[_\-\s]?hair)$",
    ];

    for pat in patterns {
        let re = Regex::new(pat).unwrap();
        let candidate = re
            .replace(s, "")
            .trim_end_matches(['_', '-', ' '])
            .trim()
            .to_string();
        if !candidate.is_empty() && candidate.len() < s.len() {
            return candidate;
        }
    }

    s.to_string()
}

fn build_casp_group_items(
    package: &DBPF<'_>,
    query: &str,
    name_map: &BTreeMap<u64, String>,
) -> Vec<ResourceItem> {
    let mut bodyhair_groups: HashMap<String, Vec<&DBPFEntry<'_>>> = HashMap::new();
    let mut singles: Vec<ResourceItem> = Vec::new();

    for entry in package
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_CASP)
    {
        let label = object_display_label(package, entry, name_map);
        if is_bodyhair_casp(entry) {
            let base = normalized_bodyhair_name(&label);
            bodyhair_groups.entry(base).or_default().push(entry);
        } else {
            let item = build_item(package, entry, name_map);
            if query.is_empty()
                || item.label.to_lowercase().contains(query)
                || item.key.to_lowercase().contains(query)
                || item.kind.to_lowercase().contains(query)
                || item.details.to_lowercase().contains(query)
            {
                singles.push(item);
            }
        }
    }

    let mut items = Vec::new();
    for (base, mut entries) in bodyhair_groups {
        entries.sort_by_key(|entry| entry.instance);
        let first = entries[0];
        let joined_key = entries
            .iter()
            .map(|entry| key_string(entry))
            .collect::<Vec<_>>()
            .join("||");
        let label = format!("{}-BodyHair", base);
        let details = format!(
            "{} arquivos body hair agrupados • Type 0x{:08X} • Group 0x{:08X}",
            entries.len(),
            first.resource_type,
            first.resource_group
        );
        let item = ResourceItem {
            label,
            key: joined_key,
            kind: kind_from_type(first.resource_type).to_string(),
            details,
            usage_label: None,
            content_categories: vec!["Body Hair".to_string()],
        };
        if query.is_empty()
            || item.label.to_lowercase().contains(query)
            || item.key.to_lowercase().contains(query)
            || item.kind.to_lowercase().contains(query)
            || item.details.to_lowercase().contains(query)
        {
            items.push(item);
        }
    }

    items.extend(singles);
    items.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
    items
}

#[derive(Clone, Debug)]
struct CaspFolderInfo {
    main_category: String,
    sub_category: Option<String>,
    age_folder: String,
    gender_folder: String,
    use_age_folder: bool,
    use_gender_folder: bool,
}

fn casp_parse_core_fields(data: &[u8]) -> Option<(u32, u32, u32)> {
    if data.len() < 12 {
        return None;
    }
    let mut offset = 8usize;
    let preset_count = read_le_u32(data, offset)? as usize;
    offset += 4;
    if preset_count > 4096 {
        return None;
    }
    for _ in 0..preset_count {
        let xml_len = read_le_i32(data, offset)? as usize;
        offset += 4;
        let xml_bytes = xml_len.checked_mul(2)?;
        let xml_end = offset.checked_add(xml_bytes)?;
        if xml_len > 1_000_000 || xml_end > data.len() {
            return None;
        }
        offset = xml_end;
        offset = offset.checked_add(4)?;
        if offset > data.len() {
            return None;
        }
    }
    let _unknown1_name = read_be_7bit_string(data, &mut offset)?;
    offset = offset.checked_add(4)?;
    offset = offset.checked_add(1)?;
    if offset + 12 > data.len() {
        return None;
    }
    let clothing = read_le_u32(data, offset)?;
    offset += 4;
    let data_type = read_le_u32(data, offset)?;
    offset += 4;
    let age_gender = read_le_u32(data, offset)?;
    Some((clothing, data_type, age_gender))
}

fn casp_age_folder(age_bits: u32) -> String {
    let known_mask = 0x01 | 0x02 | 0x04 | 0x08 | 0x10 | 0x20 | 0x40;
    let bits = age_bits & known_mask;
    if bits == (0x10 | 0x20) {
        return "Adult".to_string();
    }
    let mut names = Vec::new();
    if (bits & 0x01) != 0 {
        names.push("Baby");
    }
    if (bits & 0x02) != 0 {
        names.push("Toddler");
    }
    if (bits & 0x04) != 0 {
        names.push("Child");
    }
    if (bits & 0x08) != 0 {
        names.push("Teen");
    }
    if (bits & 0x10) != 0 {
        names.push("YoungAdult");
    }
    if (bits & 0x20) != 0 {
        names.push("Adult");
    }
    if (bits & 0x40) != 0 {
        names.push("Elder");
    }
    if names.is_empty() {
        "UnknownAge".to_string()
    } else if names.len() == 1 {
        names[0].to_string()
    } else {
        names.join("-")
    }
}

fn casp_gender_folder(age_gender: u32) -> String {
    let gender_bits = (age_gender >> 12) & 0x3;
    match gender_bits {
        0x1 => "Male".to_string(),
        0x2 => "Female".to_string(),
        0x3 => "Unisex".to_string(),
        _ => "UnknownGender".to_string(),
    }
}

fn casp_makeup_subcategory(clothing: u32) -> Option<&'static str> {
    match clothing {
        0x00000011 => Some("Lipstick"),
        0x00000012 => Some("Eyeshadow"),
        0x00000013 => Some("Eyeliner"),
        0x00000014 => Some("Blush"),
        0x00000015 => Some("Makeup"),
        0x0000001A => Some("Mascara"),
        0x0000001B => Some("Moles"),
        0x0000001C => Some("Freckles"),
        0x0000001D => Some("Weathering"),
        0x00000021 => Some("Tattoo"),
        0x00000022 => Some("TattooTemplate"),
        0x00000023 => Some("Dental"),
        0x00000026 => Some("BirthMark"),
        _ => None,
    }
}

fn casp_accessories_subcategory(clothing: u32) -> Option<&'static str> {
    match clothing {
        0x00000009 => Some("Necklace"),
        0x0000000A => Some("NoseRing"),
        0x0000000B | 0x0000001E | 0x0000001F => Some("Earrings"),
        0x0000000C => Some("Glasses"),
        0x0000000D => Some("Bracelets"),
        0x0000000E | 0x0000000F => Some("Rings"),
        0x00000018 => Some("Gloves"),
        0x00000019 => Some("Socks"),
        0x00000020 => Some("ArmBand"),
        0x00000024 | 0x00000025 => Some("Garters"),
        _ => None,
    }
}

fn casp_folder_info(
    entry: &DBPFEntry<'_>,
    _name_map: &BTreeMap<u64, String>,
) -> Option<CaspFolderInfo> {
    if entry.resource_type != TYPE_CASP {
        return None;
    }
    let (clothing, data_type, age_gender) = casp_parse_core_fields(entry.data())?;
    let is_body_hair = matches!(clothing, 0x00000027..=0x0000002E);
    if is_body_hair {
        return Some(CaspFolderInfo {
            main_category: "Hair".to_string(),
            sub_category: Some("Body Hair".to_string()),
            age_folder: String::new(),
            gender_folder: String::new(),
            use_age_folder: false,
            use_gender_folder: false,
        });
    }

    let age_folder = casp_age_folder(age_gender & 0x7F);
    let gender_folder = casp_gender_folder(age_gender);

    let (main_category, sub_category, use_age_folder, use_gender_folder) =
        if let Some(sub) = casp_makeup_subcategory(clothing) {
            ("Makeup".to_string(), Some(sub.to_string()), true, true)
        } else if let Some(sub) = casp_accessories_subcategory(clothing) {
            ("Accessories".to_string(), Some(sub.to_string()), true, true)
        } else {
            match clothing {
                // s3pi CASPart ClothingType (BodyTypes): the category comes
                // from this field alone, never from the file name.
                0x00000001 | 0x00000002 => {
                    ("Hair".to_string(), Some("Hair".to_string()), true, true)
                }
                0x00000003 => ("Face Parts".to_string(), None, true, true),
                0x00000010 => ("Hair".to_string(), Some("Beard".to_string()), false, false),
                0x00000016 => (
                    "Hair".to_string(),
                    Some("Eyebrows".to_string()),
                    true,
                    false,
                ),
                0x00000004 | 0x00000005 | 0x00000006 => {
                    ("Clothing".to_string(), None, true, true)
                }
                0x00000007 => (
                    "Clothing".to_string(),
                    Some("Shoes".to_string()),
                    true,
                    true,
                ),
                0x00000008 => (
                    "Accessories".to_string(),
                    Some("Accessories".to_string()),
                    true,
                    true,
                ),
                0x00000017 => ("Eyes".to_string(), None, true, true),
                0x0000002F | 0x00000030 | 0x00000031 | 0x00000032 | 0x0000003B => (
                    "Pet Parts".to_string(),
                    Some("Pet Parts".to_string()),
                    false,
                    false,
                ),
                0x00000035 | 0x00000036 => (
                    "Pet Parts".to_string(),
                    Some("Pet Coats".to_string()),
                    false,
                    false,
                ),
                0x00000033 | 0x00000034 | 0x00000037 | 0x00000038 | 0x00000039
                | 0x0000003A => (
                    "Pet Parts".to_string(),
                    Some("Pet Accessories".to_string()),
                    false,
                    false,
                ),
                _ => {
                    if (data_type & 0x00000010) != 0 {
                        (
                            "Accessories".to_string(),
                            Some("Accessories".to_string()),
                            true,
                            true,
                        )
                    } else if (data_type & 0x00000001) != 0 {
                        ("Hair".to_string(), Some("Hair".to_string()), true, true)
                    } else if (data_type & 0x00000008) != 0 {
                        ("Clothing".to_string(), None, true, true)
                    } else {
                        return None;
                    }
                }
            }
        };

    Some(CaspFolderInfo {
        main_category,
        sub_category,
        age_folder,
        gender_folder,
        use_age_folder,
        use_gender_folder,
    })
}

fn push_unique_category(categories: &mut Vec<String>, category: &str) {
    if !categories.iter().any(|existing| existing == category) {
        categories.push(category.to_string());
    }
}

fn casp_content_category(info: Option<CaspFolderInfo>) -> &'static str {
    // Category comes only from the CASP ClothingType parsed into
    // CaspFolderInfo (the s3pi BodyTypes). Words in the file name must
    // never decide it: a hair or makeup named "...Eye..." is not Eyes.
    let Some(info) = info else {
        return "Other CASP";
    };

    match (info.main_category.as_str(), info.sub_category.as_deref()) {
        ("Hair", Some("Body Hair")) => "Body Hair",
        ("Hair", Some("Beard")) => "Facial Hair",
        ("Hair", Some("Eyebrows")) => "Eyebrows",
        ("Hair", _) => "Hair",
        ("Clothing", Some("Shoes")) => "Shoes",
        ("Clothing", _) => "Clothes",
        ("Accessories", _) => "Accessories",
        ("Makeup", Some("Moles" | "Freckles" | "Weathering" | "BirthMark")) => "Skin Details",
        ("Makeup", Some("Tattoo" | "TattooTemplate")) => "Tattoos",
        ("Makeup", Some("Dental")) => "Teeth",
        ("Makeup", _) => "Makeup",
        ("Face Parts", _) => "Face Parts",
        ("Eyes", _) => "Eyes",
        ("Pet Parts", Some("Pet Coats")) => "Pet Coats",
        ("Pet Parts", Some("Pet Accessories")) => "Pet Accessories",
        ("Pet Parts", _) => "Pet Parts",
        _ => "Other CASP",
    }
}

fn object_content_category(label: &str) -> &'static str {
    let lowered = label.to_ascii_lowercase();
    let contains_any = |needles: &[&str]| needles.iter().any(|needle| lowered.contains(needle));

    if contains_any(&["door", "arch"]) {
        "Doors & Arches"
    } else if contains_any(&["window"]) {
        "Windows"
    } else if contains_any(&["fence", "gate"]) {
        "Fences & Gates"
    } else if contains_any(&["stair", "railing"]) {
        "Stairs & Railings"
    } else if contains_any(&["column"]) {
        "Columns"
    } else if contains_any(&["foundation"]) {
        "Foundations"
    } else if contains_any(&["wall"]) {
        "Walls"
    } else if contains_any(&["floor"]) {
        "Floors"
    } else if contains_any(&["ceiling"]) {
        "Ceilings"
    } else if contains_any(&["roof"]) {
        "Roofs"
    } else if contains_any(&["fireplace", "chimney"]) {
        "Fireplaces & Chimneys"
    } else if contains_any(&["plant", "tree", "rock", "shrub"]) {
        "Plants & Rocks"
    } else if contains_any(&["terrain paint"]) {
        "Terrain Paints"
    } else if contains_any(&["terrain"]) {
        "Terrain Tools"
    } else if contains_any(&["pool", "fountain"]) {
        "Pools & Fountains"
    } else if contains_any(&["elevator"]) {
        "Elevators"
    } else if contains_any(&["rabbit hole", "rabbithole"]) {
        "Rabbit Holes"
    } else if contains_any(&["shell"]) {
        "Building Shells"
    } else if contains_any(&["landmark"]) {
        "Landmarks"
    } else if contains_any(&["blueprint"]) {
        "Blueprints"
    } else if contains_any(&["resort"]) {
        "Resort"
    } else if contains_any(&["debug"]) {
        "Debug"
    } else if contains_any(&["bed", "chair", "sofa", "loveseat", "seat", "bench"]) {
        "Comfort"
    } else if contains_any(&["table", "desk", "counter", "surface", "shelf"]) {
        "Surfaces"
    } else if contains_any(&["dresser", "cabinet", "storage", "bookcase"]) {
        "Storage"
    } else if contains_any(&["fridge", "stove", "oven", "dishwasher", "washer", "dryer"]) {
        "Appliances"
    } else if contains_any(&["tv", "stereo", "computer", "phone", "electronic"]) {
        "Electronics"
    } else if contains_any(&["toilet", "sink", "shower", "tub", "bath", "plumbing"]) {
        "Plumbing"
    } else if contains_any(&["lamp", "light", "lighting"]) {
        "Lighting"
    } else if contains_any(&["decor", "painting", "sculpture", "rug", "curtain", "mirror"]) {
        "Decor"
    } else if contains_any(&["game", "arcade", "instrument", "entertainment"]) {
        "Entertainment"
    } else if contains_any(&["toy", "crib", "kids", "child"]) {
        "Kids"
    } else if contains_any(&["car", "bike", "vehicle", "boat"]) {
        "Vehicles"
    } else if contains_any(&["pet"]) {
        "Pets"
    } else if contains_any(&["stage", "show"]) {
        "Show Stage"
    } else {
        "Other Objects"
    }
}

fn content_categories_for_key(
    package: &DBPF<'_>,
    key: &str,
    name_map: &BTreeMap<u64, String>,
) -> Vec<String> {
    let mut categories = Vec::new();
    let Ok(parts) = parse_key(key) else {
        return categories;
    };

    match parts.resource_type {
        TYPE_FACE => push_unique_category(&mut categories, "Sliders"),
        TYPE_SKINTONE => push_unique_category(&mut categories, "Skins"),
        TYPE_CASP => {
            let entry = package.files.iter().find(|entry| {
                entry.resource_type == parts.resource_type
                    && entry.resource_group == parts.resource_group
                    && entry.instance == parts.instance
            });
            if let Some(entry) = entry {
                push_unique_category(
                    &mut categories,
                    casp_content_category(casp_folder_info(entry, name_map)),
                );
            } else {
                push_unique_category(&mut categories, "Other CASP");
            }
        }
        TYPE_OBJD => {
            let label = package
                .files
                .iter()
                .find(|entry| {
                    entry.resource_type == parts.resource_type
                        && entry.resource_group == parts.resource_group
                        && entry.instance == parts.instance
                })
                .map(|entry| object_display_label(package, entry, name_map))
                .unwrap_or_default();
            push_unique_category(&mut categories, object_content_category(&label));
        }
        _ => {}
    }
    categories
}

fn content_categories_for_keys(
    package: &DBPF<'_>,
    keys: &[String],
    name_map: &BTreeMap<u64, String>,
) -> Vec<String> {
    let mut categories = Vec::new();
    for key in keys {
        for part in key.split("||") {
            for category in content_categories_for_key(package, part, name_map) {
                push_unique_category(&mut categories, &category);
            }
        }
    }
    categories
}


fn multi_export_root(destination_folder: &str, package_path: &str) -> PathBuf {
    let package_name = Path::new(package_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("Export");

    PathBuf::from(destination_folder).join(package_name)
}

fn read_7bit_encoded_int(data: &[u8], offset: &mut usize) -> Option<usize> {
    let mut value: usize = 0;
    let mut shift = 0usize;
    loop {
        let byte = *data.get(*offset)?;
        *offset += 1;
        value |= ((byte & 0x7F) as usize) << shift;
        if (byte & 0x80) == 0 {
            return Some(value);
        }
        shift += 7;
        if shift > (usize::BITS as usize - 7) {
            return None;
        }
    }
}

fn read_be_7bit_string(data: &[u8], offset: &mut usize) -> Option<String> {
    let byte_len = read_7bit_encoded_int(data, offset)?;
    if byte_len == 0 {
        return Some(String::new());
    }
    let end = offset.checked_add(byte_len)?;
    let raw = data.get(*offset..end)?;
    if raw.len() % 2 != 0 {
        return None;
    }
    let mut words = Vec::with_capacity(raw.len() / 2);
    for chunk in raw.chunks_exact(2) {
        words.push(u16::from_be_bytes([chunk[0], chunk[1]]));
    }
    *offset = end;
    Some(String::from_utf16_lossy(&words))
}

fn casp_unknown1_name(data: &[u8]) -> Option<String> {
    if data.len() < 12 {
        return None;
    }

    let mut offset = 8usize; // version + tgiPosn

    let preset_count = read_le_u32(data, offset)? as usize;
    offset += 4;

    if preset_count > 4096 {
        return None;
    }

    for _ in 0..preset_count {
        let xml_len = read_le_i32(data, offset)? as usize;
        offset += 4;

        let xml_bytes = xml_len.checked_mul(2)?;
        let xml_end = offset.checked_add(xml_bytes)?;
        if xml_len > 1_000_000 || xml_end > data.len() {
            return None;
        }
        offset = xml_end;

        // preset unknown1
        offset = offset.checked_add(4)?;
        if offset > data.len() {
            return None;
        }
    }

    let name = read_be_7bit_string(data, &mut offset)?;
    let trimmed = name.trim_matches('\0').trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_key_names_data(data: &[u8]) -> BTreeMap<u64, String> {
    let mut names = BTreeMap::new();
    if data.len() < 8 {
        return names;
    }
    let Some(count) = read_le_u32(data, 4).map(|v| v as usize) else {
        return names;
    };
    if count > 100_000 {
        return names;
    }

    let mut offset = 8usize;
    for _ in 0..count {
        if offset + 12 > data.len() {
            break;
        }
        let Some(instance) = read_le_u64(data, offset) else {
            break;
        };
        let Some(length) = read_le_u32(data, offset + 8).map(|v| v as usize) else {
            break;
        };
        offset += 12;
        if length > 4096 || offset + length > data.len() {
            break;
        }
        let raw = &data[offset..offset + length];
        offset += length;
        let name = String::from_utf8_lossy(raw)
            .trim_matches('\0')
            .trim()
            .to_string();
        if !name.is_empty() {
            names.entry(instance).or_insert(name);
        }
    }
    names
}

fn build_key_data_from_names(names: &BTreeMap<u64, String>) -> Vec<u8> {
    let mut out =
        Vec::with_capacity(8 + names.values().map(|name| 12 + name.len()).sum::<usize>());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&(names.len() as u32).to_le_bytes());
    for (instance, name) in names {
        let raw = name.as_bytes();
        out.extend_from_slice(&instance.to_le_bytes());
        out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        out.extend_from_slice(raw);
    }
    out
}

fn raw_package_key_names(package: &DBPF<'_>) -> BTreeMap<u64, String> {
    let mut names = BTreeMap::new();
    for entry in package
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_KEY)
    {
        for (instance, name) in parse_key_names_data(entry.data()) {
            names.entry(instance).or_insert(name);
        }
    }
    names
}

fn normalized_key_resource_name(name: &str) -> String {
    let original = name.trim_matches('\0').trim();
    if original.is_empty() {
        return String::new();
    }

    let mut current = original;
    loop {
        let Some((base, suffix)) = current.rsplit_once('_') else {
            break;
        };
        if base.is_empty() || suffix.is_empty() {
            break;
        }

        let token_end = suffix
            .find(|ch: char| ch.is_ascii_digit())
            .unwrap_or(suffix.len());
        let token = suffix[..token_end].to_ascii_uppercase();
        let numeric = &suffix[token_end..];
        let numeric_ok = numeric.is_empty() || numeric.chars().all(|ch| ch.is_ascii_digit());

        let technical = matches!(
            token.as_str(),
            "BONE"
                | "GEOM"
                | "IMG"
                | "IMAG"
                | "LOD"
                | "MLOD"
                | "MODL"
                | "VPXY"
                | "TXTC"
                | "BGEO"
                | "FBLN"
                | "BBLN"
                | "BOND"
                | "RIG"
                | "ICON"
                | "THUM"
                | "XML"
        );

        if !technical || !numeric_ok {
            break;
        }
        current = base;
    }

    current.to_string()
}

fn safe_package_resource_names(package: &DBPF<'_>) -> BTreeMap<u64, String> {
    let mut names: BTreeMap<u64, String> = raw_package_key_names(package)
        .into_iter()
        .map(|(instance, name)| (instance, normalized_key_resource_name(&name)))
        .filter(|(_, name)| !name.is_empty())
        .collect();

    for entry in package
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_CASP)
    {
        if names
            .get(&entry.instance)
            .map(|name| !name.trim().is_empty())
            .unwrap_or(false)
        {
            continue;
        }
        if let Some(name) = casp_unknown1_name(entry.data()) {
            names.insert(entry.instance, name);
        }
    }

    // Match the Splitter's object naming fallbacks so logical dependency families
    // stay stable even when a merged package has incomplete _KEY metadata.
    for entry in package
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_OBJD)
    {
        if names
            .get(&entry.instance)
            .map(|name| !name.trim().is_empty())
            .unwrap_or(false)
        {
            continue;
        }

        let fallback = objd_catalog_name(entry.data())
            .or_else(|| {
                package.files.iter().find_map(|candidate| {
                    if candidate.resource_type != TYPE_XML || candidate.instance != entry.instance {
                        return None;
                    }
                    let text = String::from_utf8_lossy(candidate.data());
                    extract_xml_value_attr(&text, "daeFileName")
                })
            })
            .or_else(|| {
                package.files.iter().find_map(|candidate| {
                    if candidate.resource_type != TYPE_OBJK || candidate.instance != entry.instance {
                        return None;
                    }
                    objk_script_class_name(candidate.data())
                })
            });

        if let Some(name) = fallback {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                names.insert(entry.instance, trimmed.to_string());
            }
        }
    }

    // Latest Splitter merges intentionally remove per-source _KEY resources.
    // Their embedded manifest still gives every anchor a reliable original package name.
    if let Ok(Some(manifest)) = read_from_dbpf(package) {
        for source in &manifest.packages {
            let stem = Path::new(&source.name)
                .file_stem()
                .and_then(|value| value.to_str())
                .filter(|value| !value.is_empty())
                .unwrap_or(&source.name)
                .to_string();
            for anchor in &source.anchors {
                if let Ok(parts) = parse_key(&anchor.key) {
                    names.insert(parts.instance, stem.clone());
                }
            }
        }
    }

    names
}

fn build_filtered_key_data(package: &DBPF<'_>, selected_keys: &HashSet<String>) -> Vec<u8> {
    // Use normalized names only for dependency discovery. The cloned _KEY must
    // preserve the original strings exactly, like the Splitter does.
    let name_map = raw_package_key_names(package);
    let mut filtered: BTreeMap<u64, String> = BTreeMap::new();

    for key in selected_keys {
        let Ok(parts) = parse_key(key) else {
            continue;
        };
        if parts.resource_type == TYPE_KEY {
            continue;
        }
        let Some(name) = name_map.get(&parts.instance) else {
            continue;
        };
        let trimmed = name.trim_matches('\0').trim();
        if trimmed.is_empty() {
            continue;
        }
        filtered
            .entry(parts.instance)
            .or_insert_with(|| trimmed.to_string());
    }

    build_key_data_from_names(&filtered)
}

fn has_type_key(selected_keys: &HashSet<String>) -> bool {
    selected_keys.iter().any(|key| {
        parse_key(key)
            .map(|parts| parts.resource_type == TYPE_KEY)
            .unwrap_or(false)
    })
}

fn sanitize_file_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => out.push('_'),
            c if c.is_control() => out.push('_'),
            c => out.push(c),
        }
    }
    let trimmed = out.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        "resource".to_string()
    } else {
        trimmed.to_string()
    }
}

fn short_hex(value: u64) -> String {
    format!("{:04X}", value & 0xFFFF)
}

fn stable_name_id(name: &str) -> u64 {
    let digest = Sha256::digest(name.as_bytes());
    u64::from_le_bytes(digest[0..8].try_into().unwrap())
}

fn fallback_sim_name(sim_id: u64) -> String {
    sanitize_file_name(&format!("Sim [{}]", short_hex(sim_id)))
}


fn world_name_from_nhd(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .filter(|stem| !stem.trim().is_empty())
        .map(|stem| sanitize_file_name(&stem))
        .unwrap_or_else(|| "World".to_string())
}

fn usage_context_key(context: &UsageContext) -> String {
    match context {
        UsageContext::Sim {
            sim_id,
            household_id,
            is_npc,
            ..
        } => format!(
            "sim:{}:{}:{}",
            sim_id,
            household_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "none".to_string()),
            is_npc
        ),
        UsageContext::HouseholdObjects {
            household_id,
            lot_id,
            ..
        } => format!(
            "household-objects:{}:{}",
            household_id,
            lot_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "none".to_string())
        ),
        UsageContext::CommunityLot {
            lot_id, world_id, ..
        } => format!(
            "community-lot:{}:{}",
            lot_id,
            world_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "none".to_string())
        ),
        UsageContext::ResidentialLot {
            lot_id, world_id, ..
        } => format!(
            "residential-lot:{}:{}",
            lot_id,
            world_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "none".to_string())
        ),
        UsageContext::World {
            world_id,
            world_name,
        } => format!(
            "world:{}:{}",
            world_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "none".to_string()),
            world_name
        ),
        UsageContext::Unresolved => "unresolved".to_string(),
    }
}

fn usage_context_label(context: &UsageContext) -> String {
    match context {
        UsageContext::Sim {
            sim_id,
            sim_name,
            household_id,
            household_name,
            ..
        } => {
            let sim_name = unique_fallback_name(sim_name, *sim_id, "Sim");
            match (household_id, household_name.as_deref()) {
                (Some(household_id), Some(household_name)) => {
                    let household_name =
                        unique_fallback_name(household_name, *household_id, "Household");
                    format!("Household: {household_name} · Sim: {sim_name}")
                }
                _ => format!("Sim: {sim_name}"),
            }
        }
        UsageContext::HouseholdObjects {
            household_id,
            household_name,
            ..
        } => {
            let household_name = unique_fallback_name(household_name, *household_id, "Household");
            format!("Household Objects: {household_name}")
        }
        UsageContext::CommunityLot {
            lot_id, lot_name, ..
        } => {
            let lot_name = unique_fallback_name(lot_name, *lot_id, "Lot");
            format!("Community Lot: {lot_name}")
        }
        UsageContext::ResidentialLot {
            lot_id, lot_name, ..
        } => {
            let lot_name = unique_fallback_name(lot_name, *lot_id, "Lot");
            format!("Residential Lot: {lot_name}")
        }
        UsageContext::World { world_name, .. } => {
            let world_name = sanitize_file_name(world_name);
            let world_name = if world_name.trim().is_empty() || world_name == "resource" {
                "World".to_string()
            } else {
                world_name
            };
            format!("World: {world_name}")
        }
        UsageContext::Unresolved => "Unresolved".to_string(),
    }
}

fn unique_fallback_name(name: &str, id: u64, label: &str) -> String {
    let sanitized = sanitize_file_name(name);
    if sanitized == "resource" || sanitized.trim().is_empty() {
        sanitize_file_name(&format!("{label} [{}]", short_hex(id)))
    } else {
        sanitized
    }
}

fn usage_contexts_for_keys(
    keys: &[String],
    usage_by_key: &HashMap<String, Vec<UsageContext>>,
) -> Vec<(UsageContext, Vec<String>)> {
    let mut grouped: Vec<(UsageContext, Vec<String>)> = Vec::new();
    for key in expand_compound_keys(&keys.iter().cloned().collect::<HashSet<_>>()) {
        let Some(contexts) = usage_by_key.get(&key) else {
            continue;
        };
        for context in contexts {
            match grouped.iter_mut().find(|(existing, _)| existing == context) {
                Some((_, keys)) => {
                    if !keys.iter().any(|existing| existing == &key) {
                        keys.push(key.clone());
                    }
                }
                None => grouped.push((context.clone(), vec![key.clone()])),
            }
        }
    }
    grouped
}

fn verify_stats_for_items(
    find_keys: &HashSet<String>,
    items: &[FoundPackage],
    suppressed_candidates: usize,
    usage_data: Option<&InputUsageData>,
) -> VerifyStats {
    let referenced = expand_compound_keys(find_keys);
    let mut covered = HashSet::new();

    for item in items {
        let item_keys = item.selected_keys.iter().cloned().collect::<HashSet<_>>();
        for key in expand_compound_keys(&item_keys) {
            if referenced.contains(&key) {
                covered.insert(key);
            }
        }
    }

    let mut missing_keys = referenced.difference(&covered).cloned().collect::<Vec<_>>();
    missing_keys.sort_unstable();

    let mut sim_ids = HashSet::new();
    let mut household_ids = HashSet::new();
    let mut lot_ids = HashSet::new();
    let mut world_ids = HashSet::new();

    if let Some(data) = usage_data {
        for reference in &data.usage {
            match &reference.context {
                UsageContext::Sim {
                    sim_id,
                    household_id,
                    ..
                } => {
                    sim_ids.insert(*sim_id);
                    if let Some(id) = household_id {
                        household_ids.insert(*id);
                    }
                }
                UsageContext::HouseholdObjects {
                    household_id,
                    lot_id,
                    ..
                } => {
                    household_ids.insert(*household_id);
                    if let Some(id) = lot_id {
                        lot_ids.insert(*id);
                    }
                }
                UsageContext::CommunityLot {
                    lot_id, world_id, ..
                }
                | UsageContext::ResidentialLot {
                    lot_id, world_id, ..
                } => {
                    lot_ids.insert(*lot_id);
                    if let Some(id) = world_id {
                        world_ids.insert(format!("id:{id}"));
                    }
                }
                UsageContext::World {
                    world_id,
                    world_name,
                } => {
                    world_ids.insert(
                        world_id
                            .map(|id| format!("id:{id}"))
                            .unwrap_or_else(|| format!("name:{}", world_name.to_lowercase())),
                    );
                }
                UsageContext::Unresolved => {}
            }
        }
    }

    VerifyStats {
        referenced_keys: referenced.len(),
        matched_keys: covered.len(),
        missing_keys,
        found_items: items.len(),
        suppressed_candidates,
        sim_contexts: sim_ids.len(),
        household_contexts: household_ids.len(),
        lot_contexts: lot_ids.len(),
        world_contexts: world_ids.len(),
    }
}

fn export_file_name(entry: &DBPFEntry<'_>, name_map: &BTreeMap<u64, String>) -> String {
    let base = name_map
        .get(&entry.instance)
        .cloned()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| {
            format!(
                "{}-{}",
                kind_from_type(entry.resource_type),
                key_string(entry).replace(':', "_")
            )
        });
    let base = if entry.resource_type == TYPE_SKINTONE {
        let stem = Path::new(&base)
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_else(|| base.clone());
        normalized_tone_name(&stem)
    } else {
        base
    };
    format!(
        "{}.{}",
        sanitize_file_name(&base),
        extension_from_type(entry.resource_type)
    )
}

fn export_file_stem(entry: &DBPFEntry<'_>, name_map: &BTreeMap<u64, String>) -> String {
    let file_name = export_file_name(entry, name_map);
    Path::new(&file_name)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or(file_name)
}

fn tone_display_name(entry: &DBPFEntry<'_>, name_map: &BTreeMap<u64, String>) -> String {
    normalized_tone_name(&export_file_stem(entry, name_map))
}

fn normalized_face_name(name: &str) -> String {
    let mut s = name.trim().to_string();
    loop {
        let trimmed = s.trim_end();
        let mut changed = false;
        for suffix in ["Left", "Right"] {
            if trimmed.len() > suffix.len()
                && trimmed.to_lowercase().ends_with(&suffix.to_lowercase())
            {
                s = trimmed[..trimmed.len() - suffix.len()]
                    .trim_end_matches(['_', '-', ' '])
                    .to_string();
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    s
}

fn normalized_face_bundle_name(name: &str) -> String {
    let mut s = name.trim().to_string();
    loop {
        let trimmed = s.trim_end();
        let lower = trimmed.to_lowercase();
        let mut changed = false;
        for suffix in ["male", "female", "left", "right"] {
            if lower.ends_with(suffix) && trimmed.len() > suffix.len() {
                s = trimmed[..trimmed.len() - suffix.len()]
                    .trim_end_matches(['_', '-', ' '])
                    .to_string();
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    s
}

fn text_matches_face_bundle(text: &str, bundle_base: &str) -> bool {
    let target = normalized_face_name(bundle_base).trim().to_lowercase();
    if target.is_empty() {
        return false;
    }

    for piece in text.split(|c: char| c == '\0' || c == '\n' || c == '\r') {
        let normalized = normalized_face_name(piece).trim().to_lowercase();
        if normalized.is_empty() {
            continue;
        }
        if normalized == target || normalized.contains(&target) {
            return true;
        }
    }

    false
}

fn extract_ascii_runs(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = Vec::new();

    for &b in data {
        let printable = matches!(b, 0x20..=0x7E) || b == b'\t';
        if printable {
            buf.push(b);
        } else {
            if buf.len() >= 4 {
                out.push(String::from_utf8_lossy(&buf).to_string());
            }
            buf.clear();
        }
    }

    if buf.len() >= 4 {
        out.push(String::from_utf8_lossy(&buf).to_string());
    }

    out
}

fn extract_utf16le_runs(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut words: Vec<u16> = Vec::new();

    for chunk in data.chunks_exact(2) {
        let w = u16::from_le_bytes([chunk[0], chunk[1]]);
        let printable = matches!(w, 0x20..=0x7E) || w == 0x0009;
        if printable {
            words.push(w);
        } else {
            if words.len() >= 4 {
                out.push(String::from_utf16_lossy(&words));
            }
            words.clear();
        }
    }

    if words.len() >= 4 {
        out.push(String::from_utf16_lossy(&words));
    }

    out
}

fn hex16_upper(value: u64) -> String {
    format!("{value:016X}")
}

fn hex16_lower(value: u64) -> String {
    format!("{value:016x}")
}

fn contains_u64_le(data: &[u8], value: u64) -> bool {
    let needle = value.to_le_bytes();
    data.windows(8).any(|w| w == needle)
}

fn contains_u64_be(data: &[u8], value: u64) -> bool {
    let needle = value.to_be_bytes();
    data.windows(8).any(|w| w == needle)
}

fn contains_utf16le_text(data: &[u8], needle: &str) -> bool {
    if needle.is_empty() || data.len() < needle.len() * 2 {
        return false;
    }

    let mut utf16 = Vec::with_capacity(needle.len() * 2);
    for w in needle.encode_utf16() {
        utf16.extend_from_slice(&w.to_le_bytes());
    }

    data.windows(utf16.len()).any(|w| w == utf16.as_slice())
}

fn stbl_references_instance_textually(data: &[u8], instance: u64) -> bool {
    let hex_upper = hex16_upper(instance);
    let hex_lower = hex16_lower(instance);

    let utf8 = String::from_utf8_lossy(data);
    if utf8.contains(&hex_upper) || utf8.contains(&hex_lower) {
        return true;
    }

    if data.windows(2).any(|pair| pair[1] == 0) {
        let utf16 = utf16le_lossy(data);
        if utf16.contains(&hex_upper) || utf16.contains(&hex_lower) {
            return true;
        }
    }

    contains_utf16le_text(data, &hex_upper) || contains_utf16le_text(data, &hex_lower)
}

fn stbl_references_fbln_instance(data: &[u8], fbln_instance: u64) -> bool {
    if stbl_references_instance_textually(data, fbln_instance) {
        return true;
    }

    if contains_u64_le(data, fbln_instance) || contains_u64_be(data, fbln_instance) {
        return true;
    }

    false
}

fn stbl_matches_face_bundle_or_fbln(
    data: &[u8],
    bundle_base: &str,
    fbln_instances: &[u64],
) -> bool {
    for &instance in fbln_instances {
        if stbl_references_fbln_instance(data, instance) {
            return true;
        }
    }

    for s in extract_ascii_runs(data) {
        if text_matches_face_bundle(&s, bundle_base) {
            return true;
        }
    }

    for s in extract_utf16le_runs(data) {
        if text_matches_face_bundle(&s, bundle_base) {
            return true;
        }
    }

    false
}

fn face_group_members(
    package: &DBPF<'_>,
    face: ResourceKeyParts,
    name_map: &BTreeMap<u64, String>,
) -> Vec<ResourceKeyParts> {
    let Some(entry) = package.files.iter().find(|entry| {
        entry.resource_type == face.resource_type
            && entry.resource_group == face.resource_group
            && entry.instance == face.instance
    }) else {
        return Vec::new();
    };

    let bundle_base = normalized_face_bundle_name(&resource_label(entry, name_map));
    let mut found: HashSet<ResourceKeyParts> = HashSet::new();
    let mut vpxy_instances: HashSet<u64> = HashSet::new();
    let allowed_face_refs = [TYPE_FACE, TYPE_BGEO, TYPE_FBLN, TYPE_VPXY];

    let mut seed_parts = Vec::new();
    let mut fbln_instances: HashSet<u64> = HashSet::new();

    for candidate in package
        .files
        .iter()
        .filter(|candidate| candidate.resource_type == TYPE_FACE)
    {
        if normalized_face_bundle_name(&resource_label(candidate, name_map))
            .eq_ignore_ascii_case(&bundle_base)
        {
            let parts = ResourceKeyParts {
                resource_type: candidate.resource_type,
                resource_group: candidate.resource_group,
                instance: candidate.instance,
            };
            seed_parts.push(parts);
            found.insert(parts);
            for companion in same_instance_companions(package, parts, false) {
                found.insert(companion);
            }
        }
    }

    for candidate in package
        .files
        .iter()
        .filter(|candidate| candidate.resource_type == TYPE_BGEO)
    {
        if normalized_face_bundle_name(&resource_label(candidate, name_map))
            .eq_ignore_ascii_case(&bundle_base)
        {
            found.insert(ResourceKeyParts {
                resource_type: candidate.resource_type,
                resource_group: candidate.resource_group,
                instance: candidate.instance,
            });
        }
    }

    for candidate in package
        .files
        .iter()
        .filter(|candidate| candidate.resource_type == TYPE_FBLN)
    {
        if normalized_face_bundle_name(&resource_label(candidate, name_map))
            .eq_ignore_ascii_case(&bundle_base)
        {
            let parts = ResourceKeyParts {
                resource_type: candidate.resource_type,
                resource_group: candidate.resource_group,
                instance: candidate.instance,
            };
            seed_parts.push(parts);
            found.insert(parts);
            fbln_instances.insert(parts.instance);
        }
    }

    // Follow direct references from FACE/FBLN resources instead of relying only on names.
    for seed in &seed_parts {
        if let Some(idx) = matching_entry_index(package, *seed) {
            let data = package.files[idx].data();
            for dep in tgi_refs_from_data(package, data, &allowed_face_refs) {
                if dep.resource_type == TYPE_VPXY {
                    vpxy_instances.insert(dep.instance);
                }
                if dep.resource_type == TYPE_FBLN {
                    fbln_instances.insert(dep.instance);
                }
                found.insert(dep);
                for companion in same_instance_companions(package, dep, false) {
                    found.insert(companion);
                }
            }
            for dep in textual_key_refs_from_data(package, data, &allowed_face_refs) {
                if dep.resource_type == TYPE_VPXY {
                    vpxy_instances.insert(dep.instance);
                }
                if dep.resource_type == TYPE_FBLN {
                    fbln_instances.insert(dep.instance);
                }
                found.insert(dep);
                for companion in same_instance_companions(package, dep, false) {
                    found.insert(companion);
                }
            }
        }
    }

    // Keep the name-based sweep too, because some merged packages rely on labels instead of direct refs.
    for candidate in package
        .files
        .iter()
        .filter(|candidate| candidate.resource_type == TYPE_VPXY)
    {
        if normalized_face_bundle_name(&resource_label(candidate, name_map))
            .eq_ignore_ascii_case(&bundle_base)
        {
            let parts = ResourceKeyParts {
                resource_type: candidate.resource_type,
                resource_group: candidate.resource_group,
                instance: candidate.instance,
            };
            found.insert(parts);
            vpxy_instances.insert(candidate.instance);
        }
    }

    for candidate in package
        .files
        .iter()
        .filter(|candidate| candidate.resource_type == TYPE_BOND)
    {
        if vpxy_instances.contains(&candidate.instance) {
            found.insert(ResourceKeyParts {
                resource_type: candidate.resource_type,
                resource_group: candidate.resource_group,
                instance: candidate.instance,
            });
        }
    }

    // Preserve resource names on export.
    for candidate in package
        .files
        .iter()
        .filter(|candidate| candidate.resource_type == TYPE_KEY)
    {
        found.insert(ResourceKeyParts {
            resource_type: candidate.resource_type,
            resource_group: candidate.resource_group,
            instance: candidate.instance,
        });
    }

    // Include only the STBL resources that belong to this slider bundle.
    let fbln_instances: Vec<u64> = fbln_instances.into_iter().collect();
    for candidate in package
        .files
        .iter()
        .filter(|candidate| candidate.resource_type == TYPE_STBL)
    {
        if stbl_matches_face_bundle_or_fbln(candidate.data(), &bundle_base, &fbln_instances) {
            found.insert(ResourceKeyParts {
                resource_type: candidate.resource_type,
                resource_group: candidate.resource_group,
                instance: candidate.instance,
            });
        }
    }

    found.into_iter().collect()
}

fn expand_selected_for_faces(
    package: &DBPF<'_>,
    selected: &HashSet<String>,
    name_map: &BTreeMap<u64, String>,
) -> HashSet<String> {
    let mut expanded = expand_compound_keys(selected);
    let base_keys: Vec<String> = expanded.iter().cloned().collect();
    for key in base_keys {
        if let Ok(parts) = parse_key(&key) {
            if parts.resource_type == TYPE_FACE {
                for dep in face_group_members(package, parts, name_map) {
                    expanded.insert(key_string_from_parts(dep));
                }
            }
        }
    }
    expanded
}

fn build_face_group_items(
    package: &DBPF<'_>,
    query: &str,
    name_map: &BTreeMap<u64, String>,
) -> Vec<ResourceItem> {
    let mut groups: HashMap<String, Vec<&DBPFEntry<'_>>> = HashMap::new();

    for entry in package
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_FACE)
    {
        let label = resource_label(entry, name_map);
        let base = normalized_face_name(&label);
        groups.entry(base).or_default().push(entry);
    }

    let mut items = Vec::new();
    for (base, mut entries) in groups {
        entries.sort_by_key(|entry| entry.instance);
        let first = entries[0];
        let joined_key = entries
            .iter()
            .map(|entry| key_string(entry))
            .collect::<Vec<_>>()
            .join("||");
        let details = if entries.len() > 1 {
            format!(
                "{} arquivos FACE agrupados • Type 0x{:08X} • Group 0x{:08X}",
                entries.len(),
                first.resource_type,
                first.resource_group
            )
        } else {
            format!(
                "Type 0x{:08X} • Group 0x{:08X}",
                first.resource_type, first.resource_group
            )
        };
        let item = ResourceItem {
            label: base,
            key: joined_key,
            kind: kind_from_type(first.resource_type).to_string(),
            details,
            usage_label: None,
            content_categories: vec!["Sliders".to_string()],
        };
        if query.is_empty()
            || item.label.to_lowercase().contains(query)
            || item.key.to_lowercase().contains(query)
            || item.kind.to_lowercase().contains(query)
            || item.details.to_lowercase().contains(query)
        {
            items.push(item);
        }
    }

    items.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
    items
}

fn tone_group_members(
    package: &DBPF<'_>,
    tone: ResourceKeyParts,
    name_map: &BTreeMap<u64, String>,
) -> Vec<ResourceKeyParts> {
    let Some(entry) = package.files.iter().find(|entry| {
        entry.resource_type == tone.resource_type
            && entry.resource_group == tone.resource_group
            && entry.instance == tone.instance
    }) else {
        return Vec::new();
    };

    let families = tone_family_names(package, name_map);
    let family_of = |candidate: &DBPFEntry<'_>| {
        families
            .get(&candidate.instance)
            .cloned()
            .unwrap_or_else(|| tone_display_name(candidate, name_map))
    };
    let base = family_of(entry);
    let mut found = HashSet::new();

    let family_tones: Vec<&DBPFEntry<'_>> = package
        .files
        .iter()
        .filter(|candidate| candidate.resource_type == TYPE_SKINTONE)
        .filter(|candidate| family_of(*candidate).eq_ignore_ascii_case(&base))
        .collect();
    let tone_instances: Vec<u64> = family_tones
        .iter()
        .map(|candidate| {
            found.insert(key_string(candidate));
            candidate.instance
        })
        .collect();

    // Textures the tones reference directly: works without names.
    for tone in &family_tones {
        for image in tone_referenced_images(package, tone) {
            found.insert(key_string_from_parts(image));
        }
    }

    for candidate in package.files.iter().filter(|candidate| {
        matches!(
            candidate.resource_type,
            TYPE_IMG | TYPE_IMAG_JPG | TYPE_IMAG_PNG | TYPE_IMAG_TGA
        )
    }) {
        let same_instance = tone_instances.contains(&candidate.instance);
        let same_name_family = name_map
            .get(&candidate.instance)
            .map(|name| {
                let lowered = name.to_lowercase();
                let lowered_base = base.to_lowercase();
                normalized_tone_name(name).eq_ignore_ascii_case(&base)
                    || lowered.starts_with(&lowered_base)
            })
            .unwrap_or(false);
        if same_instance || same_name_family {
            found.insert(key_string(candidate));
        }
    }

    for candidate in package
        .files
        .iter()
        .filter(|candidate| candidate.resource_type == TYPE_KEY)
    {
        found.insert(key_string(candidate));
    }

    let mut parts = Vec::new();
    for key in found {
        if let Ok(p) = parse_key(&key) {
            parts.push(p);
        }
    }
    parts
}

fn expand_selected_for_tones(
    package: &DBPF<'_>,
    selected: &HashSet<String>,
    name_map: &BTreeMap<u64, String>,
) -> HashSet<String> {
    let mut expanded = expand_compound_keys(selected);
    let base_keys: Vec<String> = expanded.iter().cloned().collect();
    for key in base_keys {
        if let Ok(parts) = parse_key(&key) {
            if parts.resource_type == TYPE_SKINTONE {
                for dep in tone_group_members(package, parts, name_map) {
                    expanded.insert(key_string_from_parts(dep));
                }
            }
        }
    }
    expanded
}

fn package_resource_names(package: &DBPF<'_>) -> BTreeMap<u64, String> {
    safe_package_resource_names(package)
}

fn read_7bit_encoded_usize(cur: &mut Cursor<&[u8]>) -> Option<usize> {
    let mut result: usize = 0;
    let mut shift = 0usize;
    loop {
        if shift >= usize::BITS as usize {
            return None;
        }
        let mut b = [0u8; 1];
        cur.read_exact(&mut b).ok()?;
        result |= ((b[0] & 0x7F) as usize) << shift;
        if (b[0] & 0x80) == 0 {
            return Some(result);
        }
        shift += 7;
    }
}

fn read_be_unicode_string(cur: &mut Cursor<&[u8]>) -> Option<String> {
    let byte_len = read_7bit_encoded_usize(cur)?;
    if byte_len == 0 {
        return Some(String::new());
    }
    if byte_len % 2 != 0 {
        return None;
    }

    let pos = cur.position() as usize;
    let end = pos.checked_add(byte_len)?;
    let data = cur.get_ref().get(pos..end)?;
    let mut words = Vec::with_capacity(byte_len / 2);
    for chunk in data.chunks_exact(2) {
        words.push(u16::from_be_bytes([chunk[0], chunk[1]]));
    }
    cur.set_position(end as u64);
    String::from_utf16(&words).ok()
}

fn skip_objd_material_list(cur: &mut Cursor<&[u8]>) -> Option<()> {
    let mut buf4 = [0u8; 4];
    cur.read_exact(&mut buf4).ok()?;
    let count = i32::from_le_bytes(buf4);
    if count < 0 {
        return None;
    }

    for _ in 0..(count as usize) {
        let mut one = [0u8; 1];
        cur.read_exact(&mut one).ok()?;
        let material_type = one[0];
        if material_type != 1 {
            cur.read_exact(&mut buf4).ok()?;
        }

        let after_rel = cur.position() + 4;
        cur.read_exact(&mut buf4).ok()?;
        let rel_end = u32::from_le_bytes(buf4) as u64;
        let material_end = after_rel.checked_add(rel_end)?;

        let mut buf2 = [0u8; 2];
        cur.read_exact(&mut buf2).ok()?;
        cur.read_exact(&mut buf4).ok()?;
        cur.read_exact(&mut buf4).ok()?;

        if material_end < cur.position() {
            return None;
        }
        cur.set_position(material_end);
        cur.read_exact(&mut buf4).ok()?;
    }

    Some(())
}

fn objd_common_name(data: &[u8]) -> Option<String> {
    let mut cur = Cursor::new(data);
    let mut buf4 = [0u8; 4];
    let mut buf8 = [0u8; 8];

    cur.read_exact(&mut buf4).ok()?;
    let version = u32::from_le_bytes(buf4);
    cur.read_exact(&mut buf4).ok()?;
    cur.read_exact(&mut buf4).ok()?;

    skip_objd_material_list(&mut cur)?;

    if version >= 0x16 {
        let _ = read_be_unicode_string(&mut cur)?;
    }

    cur.read_exact(&mut buf4).ok()?; // common version
    cur.read_exact(&mut buf8).ok()?; // name guid
    cur.read_exact(&mut buf8).ok()?; // desc guid
    read_be_unicode_string(&mut cur)
}

fn objd_catalog_name(data: &[u8]) -> Option<String> {
    let raw = objd_common_name(data)?;
    let trimmed = raw.trim();
    let value = trimmed
        .rsplit_once("Name:")
        .map(|(_, value)| value)
        .unwrap_or(trimmed)
        .trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn resource_label(entry: &DBPFEntry<'_>, name_map: &BTreeMap<u64, String>) -> String {
    if entry.resource_type == TYPE_OBJD {
        if let Some(name) = objd_catalog_name(entry.data()) {
            return name;
        }
    }

    name_map
        .get(&entry.instance)
        .cloned()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| {
            format!(
                "{} {:016X}",
                kind_from_type(entry.resource_type),
                entry.instance
            )
        })
}

fn extract_xml_value_attr(text: &str, key: &str) -> Option<String> {
    let needle = format!("key=\"{}\" value=\"", key);
    let start = text.find(&needle)? + needle.len();
    let tail = &text[start..];
    let end = tail.find('"')?;
    let value = tail[..end].trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn objk_script_class_name(data: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(data);
    let marker = "Sims3.Gameplay.Objects.";
    let start = text.find(marker)? + marker.len();
    let tail = &text[start..];
    let end = tail
        .find(|c: char| c == '\0' || c == '\r' || c == '\n' || c == '"' || c == '<' || c == ' ')
        .unwrap_or(tail.len());
    let value = tail[..end].rsplit('.').next()?.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn object_display_label(
    package: &DBPF<'_>,
    entry: &DBPFEntry<'_>,
    name_map: &BTreeMap<u64, String>,
) -> String {
    if entry.resource_type == TYPE_OBJD {
        if let Some(name) = objd_catalog_name(entry.data()) {
            return name;
        }

        if let Some(xml) = package.files.iter().find(|candidate| {
            candidate.resource_type == TYPE_XML && candidate.instance == entry.instance
        }) {
            let text = String::from_utf8_lossy(xml.data());
            if let Some(name) = extract_xml_value_attr(&text, "daeFileName") {
                return name;
            }
        }

        if let Some(objk) = package.files.iter().find(|candidate| {
            candidate.resource_type == TYPE_OBJK && candidate.instance == entry.instance
        }) {
            if let Some(name) = objk_script_class_name(objk.data()) {
                return name;
            }
        }
    }

    resource_label(entry, name_map)
}

fn build_item(
    package: &DBPF<'_>,
    entry: &DBPFEntry<'_>,
    name_map: &BTreeMap<u64, String>,
) -> ResourceItem {
    let kind = kind_from_type(entry.resource_type).to_string();
    let key = key_string(entry);
    let mut content_categories = content_categories_for_key(package, &key, name_map);
    let known_ea_skin_age = if entry.resource_type == TYPE_IMG && entry.resource_group == 0 {
        known_ea_skin_texture_age(entry.instance)
    } else {
        None
    };
    let details = if let Some(age) = known_ea_skin_age {
        if !content_categories.iter().any(|category| category == "Skins") {
            content_categories.push("Skins".to_string());
        }
        format!(
            "Type 0x{:08X} • Group 0x{:08X} • Textura de pele EA {age}: evidência de slot de substituição default",
            entry.resource_type, entry.resource_group
        )
    } else {
        format!(
            "Type 0x{:08X} • Group 0x{:08X}",
            entry.resource_type, entry.resource_group
        )
    };
    ResourceItem {
        label: object_display_label(package, entry, name_map),
        key,
        kind,
        details,
        usage_label: None,
        content_categories,
    }
}

fn known_ea_skin_texture_age(instance: u64) -> Option<&'static str> {
    const ADULT: &[u64] = &[
        0x185D7126C73DC404, 0x1D2F81CD966E8FDB, 0x21F6BAC9B048B934,
        0x304910BE2CB17463, 0x366FB0326A0319AB, 0x40E5744B0DBFC323,
        0x4DB46D1662895FC1, 0x4DB46D1662895FC3, 0x503C527E546E8C5F,
        0x598325880B644F6C, 0x59A633F6FB9D4A58, 0x629E533C0262E927,
        0x66F8047C00C00CBB, 0x68C8D239ADDB0E02, 0x6CA41C919ECE1BE0,
        0x6F853F0E35157E24, 0x7EDD5D417BC66680, 0xB1D30A51A5ED1903,
        0xB4CDC208D8D51BF0, 0xB4CDC208D8D51BF2, 0xDADF32123556E4CF,
        0xE45FCF7B35AF14CB,
    ];
    const CHILD: &[u64] = &[
        0x0C922BC29347CBE7, 0x0D8C9BAD0716A2E8, 0x19D137BA2DC4D6CC,
        0x19D137BA2DC4D6CE, 0x19D137BA2DC4D6CF, 0x3A25B5F4AD0E1731, 0x4F31497B853744DF,
        0x5A99DDFD77E6D8C6, 0x6A00EC677E971DA2, 0x75AECFABC8FE9707,
        0x8ACF6FE36D35C202, 0xA3ADA8D8600722B8, 0xA50790B91BBD15A1,
        0xA50790B91BBD15A3, 0xB780860913C152E6, 0xF27771ADAE43381F,
        0xF45383776C872B5C,
    ];

    if ADULT.contains(&instance) {
        Some("adulto")
    } else if CHILD.contains(&instance) {
        Some("infantil")
    } else {
        None
    }
}

fn is_known_ea_skin_tone(entry: &DBPFEntry<'_>) -> bool {
    if entry.resource_type != TYPE_SKINTONE || entry.resource_group != 0 {
        return false;
    }
    const EA_TONE_INSTANCES: &[u64] = &[
        0x15107FCE1E3B55B6, 0x262FAAF4DD56EFED, 0x2A91B8943F8375BF,
        0x2C4A4357368204F9, 0x3A667174B5B8842D, 0x419FAADB7E084236,
        0x4AC87CCEBDD2B1A2, 0x5ACC6BB31852D59A, 0x74CDD4F14DE5CE34,
        0x93FF0DAF49FC1CB4, 0xB93C88CD44494517, 0xD6C2E82F80AC7338,
        0xDC0D672E4F3DEFE8, 0xE8059D4EFFBCC3ED, 0xE8A7D5F0FEC3D90B,
    ];
    EA_TONE_INSTANCES.contains(&entry.instance)
}

/// Images (DDS/PNG/JPG/TGA) a skin tone references directly in its data, so the
/// splitter can keep a skin's DDS even when the package has no names (no _KEY).
fn tone_referenced_images(package: &DBPF<'_>, tone: &DBPFEntry<'_>) -> Vec<ResourceKeyParts> {
    let data = tone.data();
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    for window in data.windows(8) {
        let instance = u64::from_le_bytes(window.try_into().unwrap());
        if instance == 0 || instance == tone.instance || !seen.insert(instance) {
            continue;
        }
        for &index in package.entries_for_instance(instance) {
            let Some(candidate) = package.files.get(index) else { continue };
            if matches!(
                candidate.resource_type,
                TYPE_IMG | TYPE_IMAG_JPG | TYPE_IMAG_PNG | TYPE_IMAG_TGA
            ) {
                found.push(ResourceKeyParts {
                    resource_type: candidate.resource_type,
                    resource_group: candidate.resource_group,
                    instance: candidate.instance,
                });
            }
        }
    }
    found
}

/// Display name shared by all tones of one skin. Besides the "_custom_N"
/// suffix, a tone whose title is another tone's title plus a suffix
/// ("GLAM SKIN_Alien" next to "GLAM SKIN_custom_0") belongs to that skin,
/// as long as both use at least one common texture.
fn tone_family_names(
    package: &DBPF<'_>,
    name_map: &BTreeMap<u64, String>,
) -> HashMap<u64, String> {
    let tones: Vec<&DBPFEntry<'_>> = package
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_SKINTONE)
        .collect();
    let bases: Vec<String> = tones
        .iter()
        .map(|tone| tone_display_name(tone, name_map))
        .collect();
    let refs: Vec<HashSet<u64>> = tones
        .iter()
        .map(|tone| {
            tone_referenced_images(package, tone)
                .into_iter()
                .map(|parts| parts.instance)
                .collect()
        })
        .collect();

    // For each distinct title, the longest other title it extends.
    let mut parent: HashMap<String, String> = HashMap::new();
    for (index, base) in bases.iter().enumerate() {
        let lower = base.to_lowercase();
        let mut best: Option<&String> = None;
        for (other_index, other) in bases.iter().enumerate() {
            let other_lower = other.to_lowercase();
            if other_lower.is_empty() || other_lower.len() >= lower.len() {
                continue;
            }
            let extends = lower.starts_with(&other_lower)
                && matches!(lower.as_bytes()[other_lower.len()], b'_' | b' ' | b'-');
            if !extends {
                continue;
            }
            let shares_texture = refs[index].is_empty()
                || refs[other_index].is_empty()
                || !refs[index].is_disjoint(&refs[other_index]);
            if shares_texture && best.map(|b| other.len() > b.len()).unwrap_or(true) {
                best = Some(other);
            }
        }
        if let Some(best) = best {
            parent.insert(lower, best.clone());
        }
    }

    let mut families = HashMap::new();
    for (tone, base) in tones.iter().zip(bases.iter()) {
        let mut family = base.clone();
        let mut hops = 0;
        while let Some(next) = parent.get(&family.to_lowercase()) {
            family = next.clone();
            hops += 1;
            if hops > 16 {
                break;
            }
        }
        families.insert(tone.instance, family);
    }
    families
}

fn build_skintone_group_items(
    package: &DBPF<'_>,
    query: &str,
    name_map: &BTreeMap<u64, String>,
) -> Vec<ResourceItem> {
    let mut groups: HashMap<String, Vec<&DBPFEntry<'_>>> = HashMap::new();

    let families = tone_family_names(package, name_map);
    for entry in package
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_SKINTONE)
    {
        let base = families
            .get(&entry.instance)
            .cloned()
            .unwrap_or_else(|| tone_display_name(entry, name_map));
        groups.entry(base).or_default().push(entry);
    }

    let mut items = Vec::new();
    for (base, mut entries) in groups {
        entries.sort_by_key(|entry| entry.instance);
        let first = entries[0];
        let keys: Vec<String> = entries.iter().map(|entry| key_string(entry)).collect();
        let joined_key = keys.join("||");
        let details = if entries.len() > 1 {
            format!(
                "{} arquivos TONE agrupados • Type 0x{:08X} • Group 0x{:08X}",
                entries.len(),
                first.resource_type,
                first.resource_group
            )
        } else {
            format!(
                "Type 0x{:08X} • Group 0x{:08X}",
                first.resource_type, first.resource_group
            )
        };
        let ea_tone_count = entries
            .iter()
            .filter(|entry| is_known_ea_skin_tone(entry))
            .count();
        let classification = if ea_tone_count == entries.len() {
            "Evidência: TONE usa ID EA conhecido (substituição default)"
        } else if ea_tone_count == 0 {
            "Evidência: TONE fora da base EA compilada (provável skin non-default)"
        } else {
            "IDs TONE mistos; classificação Unverified"
        };
        let details = format!("{details} • {classification}");
        let item = ResourceItem {
            label: base,
            key: joined_key,
            kind: kind_from_type(first.resource_type).to_string(),
            details,
            usage_label: None,
            content_categories: vec!["Skins".to_string()],
        };
        if query.is_empty()
            || item.label.to_lowercase().contains(query)
            || item.key.to_lowercase().contains(query)
            || item.kind.to_lowercase().contains(query)
            || item.details.to_lowercase().contains(query)
        {
            items.push(item);
        }
    }

    items.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
    items
}

fn is_valid_png(data: &[u8]) -> bool {
    data.len() >= 8 && data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
}

fn encode_best_preview(entries: impl Iterator<Item = (usize, Vec<u8>)>) -> Option<String> {
    entries
        .filter_map(|(size, data)| is_valid_png(&data).then_some((size, STANDARD.encode(&data))))
        .max_by_key(|(size, _)| *size)
        .map(|(_, b64)| b64)
}

fn parse_thumbnail_triplet(value: &str) -> Option<ResourceKeyParts> {
    let mut parts = value.trim().split(':');
    let resource_type = u32::from_str_radix(parts.next()?, 16).ok()?;
    let resource_group = u32::from_str_radix(parts.next()?, 16).ok()?;
    let instance = u64::from_str_radix(parts.next()?, 16).ok()?;
    Some(ResourceKeyParts {
        resource_type,
        resource_group,
        instance,
    })
}

fn manifest_icon_ref(package: &DBPF<'_>, xml: ResourceKeyParts) -> Option<ResourceKeyParts> {
    let idx = matching_entry_index(package, xml)?;
    let text = String::from_utf8_lossy(package.files[idx].data());
    let marker = "<thumbnail>";
    let start = text.find(marker)? + marker.len();
    let end = text[start..].find("</thumbnail>")? + start;
    let parts = parse_thumbnail_triplet(text[start..end].trim())?;
    if parts.resource_type != TYPE_ICON {
        return None;
    }
    package
        .files
        .iter()
        .any(|entry| {
            entry.resource_type == parts.resource_type
                && entry.resource_group == parts.resource_group
                && entry.instance == parts.instance
        })
        .then_some(parts)
}

fn object_unique_icon_ref(package: &DBPF<'_>) -> Option<ResourceKeyParts> {
    let mut icons = package
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_ICON);
    let first = icons.next()?;
    if icons.next().is_some() {
        return None;
    }
    Some(ResourceKeyParts {
        resource_type: first.resource_type,
        resource_group: first.resource_group,
        instance: first.instance,
    })
}

fn object_manifest_icon_ref(package: &DBPF<'_>, key: ResourceKeyParts) -> Option<ResourceKeyParts> {
    let object_instance = match key.resource_type {
        TYPE_OBJD | TYPE_OBJK | TYPE_VPXY | TYPE_MODL | TYPE_MLOD | TYPE_RSLT | TYPE_FTPT
        | TYPE_LITE | TYPE_RIG => key.instance,
        _ => return None,
    };

    let object_xmls: Vec<ResourceKeyParts> = package
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_XML)
        .filter(|entry| entry.instance == object_instance || entry.instance == 0)
        .map(|entry| ResourceKeyParts {
            resource_type: entry.resource_type,
            resource_group: entry.resource_group,
            instance: entry.instance,
        })
        .collect();

    for xml in object_xmls {
        if let Some(icon) = manifest_icon_ref(package, xml) {
            return Some(icon);
        }
    }

    None
}

fn find_preview_base64(package: &DBPF<'_>, key: ResourceKeyParts) -> Option<String> {
    let thum_types = [
        TYPE_THUM_SMALL,
        TYPE_THUM_MED,
        TYPE_THUM_LARGE,
        0x0580A2B4,
        0x0580A2B5,
        0x0580A2B6,
    ];

    // 1) THUM com a mesma instance do recurso selecionado
    if let Some(b64) = encode_best_preview(
        package
            .files
            .iter()
            .filter(|entry| entry.instance == key.instance)
            .filter(|entry| {
                thum_types.contains(&entry.resource_type)
                    || (resource_is_png(entry.resource_type)
                        && matches!(
                            entry.resource_type,
                            TYPE_THUM_SMALL | TYPE_THUM_MED | TYPE_THUM_LARGE
                        ))
            })
            .map(|entry| (entry.data().len(), entry.data().to_vec())),
    ) {
        return Some(b64);
    }

    // 2) Se o próprio recurso selecionado for ICON, usar ele diretamente
    if key.resource_type == TYPE_ICON {
        if let Some(entry) = package.files.iter().find(|entry| {
            entry.resource_type == TYPE_ICON
                && entry.resource_group == key.resource_group
                && entry.instance == key.instance
        }) {
            let data = entry.data();
            if is_valid_png(data) {
                return Some(STANDARD.encode(data));
            }
        }
    }

    // 3) ICON com a mesma instance do recurso selecionado
    if let Some(b64) = encode_best_preview(
        package
            .files
            .iter()
            .filter(|entry| entry.resource_type == TYPE_ICON && entry.instance == key.instance)
            .map(|entry| (entry.data().len(), entry.data().to_vec())),
    ) {
        return Some(b64);
    }

    // 4) ICON apontado por manifest / XML de objeto
    if let Some(icon) = object_manifest_icon_ref(package, key) {
        if let Some(entry) = package.files.iter().find(|entry| {
            entry.resource_type == icon.resource_type
                && entry.resource_group == icon.resource_group
                && entry.instance == icon.instance
        }) {
            let data = entry.data();
            if is_valid_png(data) {
                return Some(STANDARD.encode(data));
            }
        }
    }

    // 5) IMG / IMAG (skin e afins)
    encode_best_preview(
        package
            .files
            .iter()
            .filter(|entry| entry.instance == key.instance)
            .filter(|entry| {
                matches!(
                    entry.resource_type,
                    TYPE_IMG | TYPE_IMAG_JPG | TYPE_IMAG_PNG | TYPE_IMAG_TGA
                )
            })
            .map(|entry| (entry.data().len(), entry.data().to_vec())),
    )
}

fn sims3_thumbnails_dir_for_hint(app: &AppHandle, root_hint: Option<&str>) -> Option<PathBuf> {
    let path = crate::game_paths::resolve_root(app, root_hint)
        .ok()?
        .join("Thumbnails");
    path.is_dir().then_some(path)
}


fn thumbnail_cache_file_order(resource_type: u32) -> [&'static str; 3] {
    const CAS: &str = "CASThumbnails.package";
    const OBJECTS: &str = "ObjectThumbnails.package";
    const DOWNLOADS: &str = "DownloadsThumbnails.package";

    match resource_type {
        TYPE_CASP | TYPE_FACE | TYPE_SKINTONE => [CAS, OBJECTS, DOWNLOADS],
        TYPE_OBJD | TYPE_OBJK | TYPE_VPXY | TYPE_MODL | TYPE_MLOD | TYPE_RSLT | TYPE_FTPT
        | TYPE_LITE | TYPE_RIG => [OBJECTS, CAS, DOWNLOADS],
        _ => [CAS, OBJECTS, DOWNLOADS],
    }
}

fn thumbnail_from_cache_package(path: &Path, instance: u64) -> Option<String> {
    // Large Sims 3 thumbnail caches can be several gigabytes. Use a memory map
    // instead of allocating a full heap copy for the automatic first preview.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !path.is_file() {
            return None;
        }
        let file = File::open(path).ok()?;
        let mmap = unsafe { Mmap::map(&file).ok()? };
        let package = DBPF::new(&mmap[..]).ok()?;
        encode_best_preview(
            package
                .files
                .iter()
                .filter(|entry| entry.instance == instance)
                .map(|entry| (entry.data().len(), entry.data().to_vec())),
        )
    }))
    .ok()
    .flatten()
}

fn external_thumbnail_base64_from_dir(
    thumbnails_dir: &Path,
    key: ResourceKeyParts,
) -> Option<String> {
    for file_name in thumbnail_cache_file_order(key.resource_type) {
        if let Some(preview) =
            thumbnail_from_cache_package(&thumbnails_dir.join(file_name), key.instance)
        {
            return Some(preview);
        }
    }
    None
}


fn matching_entry_index(package: &DBPF<'_>, parts: ResourceKeyParts) -> Option<usize> {
    package.entry_index(parts.resource_type, parts.resource_group, parts.instance)
}

fn export_folder_name(package_path: &str) -> String {
    Path::new(package_path)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}


fn read_le_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn read_le_i32(data: &[u8], offset: usize) -> Option<i32> {
    Some(i32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn read_le_u64(data: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        data.get(offset..offset + 8)?.try_into().ok()?,
    ))
}

fn known_clone_type(resource_type: u32) -> bool {
    matches!(
        resource_type,
        TYPE_CASP
            | TYPE_FACE
            | TYPE_SKINTONE
            | TYPE_PATTERN
            | TYPE_XML
            | TYPE_THUM_SMALL
            | TYPE_THUM_MED
            | TYPE_THUM_LARGE
            | TYPE_IMG
            | TYPE_IMAG_JPG
            | TYPE_IMAG_PNG
            | TYPE_IMAG_TGA
            | TYPE_GEOM
            | TYPE_VPXY
            | TYPE_MODL
            | TYPE_KEY
            | TYPE_MLOD
            | TYPE_MTST
            | TYPE_BONE
            | TYPE_TXTC
            | TYPE_BOND
            | TYPE_BBLN
            | TYPE_BGEO
            | TYPE_FBLN
            | TYPE_OBJD
            | TYPE_OBJK
            | TYPE_RSLT
            | TYPE_FTPT
            | TYPE_LITE
            | TYPE_RIG
            | TYPE_ICON
    )
}

fn parse_trailing_tgi_block_list(data: &[u8], required: &[u32]) -> Vec<ResourceKeyParts> {
    if data.len() < 17 {
        return Vec::new();
    }

    let search_start = data.len().saturating_sub(1024);
    let mut best: Vec<ResourceKeyParts> = Vec::new();
    let mut best_offset = 0usize;

    for offset in search_start..data.len() {
        let count = data[offset] as usize;
        if count == 0 || count > 128 {
            continue;
        }
        let end = offset + 1 + count * 16;
        if end > data.len() {
            continue;
        }
        if data.len() - end > 16 {
            continue;
        }

        let mut blocks = Vec::with_capacity(count);
        let mut cursor = offset + 1;
        let mut ok = true;
        let mut hits_required = 0usize;

        for _ in 0..count {
            let instance = match read_le_u64(data, cursor) {
                Some(v) => v,
                None => {
                    ok = false;
                    break;
                }
            };
            let resource_group = match read_le_u32(data, cursor + 8) {
                Some(v) => v,
                None => {
                    ok = false;
                    break;
                }
            };
            let resource_type = match read_le_u32(data, cursor + 12) {
                Some(v) => v,
                None => {
                    ok = false;
                    break;
                }
            };
            cursor += 16;

            if !known_clone_type(resource_type) {
                ok = false;
                break;
            }
            if required.contains(&resource_type) {
                hits_required += 1;
            }
            blocks.push(ResourceKeyParts {
                resource_type,
                resource_group,
                instance,
            });
        }

        if !ok || hits_required == 0 {
            continue;
        }
        if blocks.len() > best.len() || (blocks.len() == best.len() && offset > best_offset) {
            best = blocks;
            best_offset = offset;
        }
    }

    best
}

fn tgi_refs_from_data(package: &DBPF<'_>, data: &[u8], allowed: &[u32]) -> Vec<ResourceKeyParts> {
    let mut found = HashSet::new();
    if data.len() < 16 {
        return Vec::new();
    }

    for window in data.windows(16) {
        let resource_type = u32::from_le_bytes([window[0], window[1], window[2], window[3]]);
        if !allowed.contains(&resource_type) {
            continue;
        }
        let resource_group = u32::from_le_bytes([window[4], window[5], window[6], window[7]]);
        let instance = u64::from_le_bytes([
            window[8], window[9], window[10], window[11], window[12], window[13], window[14],
            window[15],
        ]);
        let parts = ResourceKeyParts {
            resource_type,
            resource_group,
            instance,
        };
        if matching_entry_index(package, parts).is_some() {
            found.insert(parts);
        }
    }

    found.into_iter().collect()
}

fn utf16le_lossy(data: &[u8]) -> String {
    let mut words = Vec::with_capacity(data.len() / 2);
    for chunk in data.chunks_exact(2) {
        words.push(u16::from_le_bytes([chunk[0], chunk[1]]));
    }
    String::from_utf16_lossy(&words)
}

fn textual_key_refs_from_text(
    package: &DBPF<'_>,
    text: &str,
    allowed: &[u32],
) -> Vec<ResourceKeyParts> {
    // Both the TS3 KEY:TYPE:GROUP:INSTANCE notation and the human-facing
    // 0xTYPE-0xGROUP-0xINSTANCE notation appear in real mod manifests.
    // Only include references that actually exist in the source DBPF.
    let re = Regex::new(
        r"(?i)(?:key:([0-9a-f]{8}):([0-9a-f]{8}):([0-9a-f]{16})|0x([0-9a-f]{8})-0x([0-9a-f]{8})-0x([0-9a-f]{16}))",
    ).unwrap();
    let mut found = HashSet::new();

    for captures in re.captures_iter(text) {
        let Some(resource_type_hex) = captures.get(1).or_else(|| captures.get(4)) else {
            continue;
        };
        let Some(resource_group_hex) = captures.get(2).or_else(|| captures.get(5)) else {
            continue;
        };
        let Some(instance_hex) = captures.get(3).or_else(|| captures.get(6)) else {
            continue;
        };
        let resource_type = match u32::from_str_radix(resource_type_hex.as_str(), 16) {
            Ok(value) if allowed.contains(&value) => value,
            _ => continue,
        };
        let resource_group = match u32::from_str_radix(resource_group_hex.as_str(), 16) {
            Ok(value) => value,
            Err(_) => continue,
        };
        let instance = match u64::from_str_radix(instance_hex.as_str(), 16) {
            Ok(value) => value,
            Err(_) => continue,
        };

        let parts = ResourceKeyParts {
            resource_type,
            resource_group,
            instance,
        };
        if matching_entry_index(package, parts).is_some() {
            found.insert(parts);
        }
    }

    found.into_iter().collect()
}

fn textual_key_refs_from_data(
    package: &DBPF<'_>,
    data: &[u8],
    allowed: &[u32],
) -> Vec<ResourceKeyParts> {
    let mut found = HashSet::new();

    let utf8 = String::from_utf8_lossy(data);
    for parts in textual_key_refs_from_text(package, &utf8, allowed) {
        found.insert(parts);
    }

    if data.windows(2).any(|pair| pair[1] == 0) {
        let utf16 = utf16le_lossy(data);
        for parts in textual_key_refs_from_text(package, &utf16, allowed) {
            found.insert(parts);
        }
    }

    found.into_iter().collect()
}

fn same_instance_companions(
    package: &DBPF<'_>,
    parts: ResourceKeyParts,
    include_thumbnails: bool,
) -> Vec<ResourceKeyParts> {
    let mut wanted: HashSet<u32> = HashSet::new();
    match parts.resource_type {
        TYPE_CASP => {
            if include_thumbnails {
                wanted.extend([TYPE_THUM_SMALL, TYPE_THUM_MED, TYPE_THUM_LARGE]);
            }
        }
        TYPE_TXTC => {
            wanted.extend([TYPE_IMG, TYPE_IMAG_JPG, TYPE_IMAG_PNG, TYPE_IMAG_TGA]);
        }
        TYPE_FACE => {
            wanted.extend([TYPE_BGEO]);
        }
        TYPE_VPXY => {
            wanted.extend([
                TYPE_BOND, TYPE_MTST, TYPE_XML, TYPE_RSLT, TYPE_FTPT, TYPE_LITE, TYPE_RIG,
            ]);
        }
        TYPE_MODL | TYPE_MLOD | TYPE_GEOM => {
            wanted.extend([TYPE_BONE]);
        }
        TYPE_OBJD | TYPE_OBJK => {
            wanted.extend([
                TYPE_VPXY, TYPE_XML, TYPE_TXTC, TYPE_RSLT, TYPE_FTPT, TYPE_LITE, TYPE_RIG,
            ]);
        }
        _ => {}
    }

    package
        .files
        .iter()
        .filter(|entry| entry.instance == parts.instance)
        .filter(|entry| {
            !(entry.resource_type == parts.resource_type
                && entry.resource_group == parts.resource_group)
        })
        .filter(|entry| wanted.contains(&entry.resource_type))
        .map(|entry| ResourceKeyParts {
            resource_type: entry.resource_type,
            resource_group: entry.resource_group,
            instance: entry.instance,
        })
        .collect()
}

fn add_key(
    resolved: &mut HashSet<String>,
    queue: &mut VecDeque<ResourceKeyParts>,
    parts: ResourceKeyParts,
) {
    let key = key_string_from_parts(parts);
    if resolved.insert(key) {
        queue.push_back(parts);
    }
}

fn enqueue_key(
    package: &DBPF<'_>,
    include_thumbnails: bool,
    resolved: &mut HashSet<String>,
    queue: &mut VecDeque<ResourceKeyParts>,
    parts: ResourceKeyParts,
) {
    add_key(resolved, queue, parts);
    for companion in same_instance_companions(package, parts, include_thumbnails) {
        add_key(resolved, queue, companion);
    }
}

fn casp_direct_refs(package: &DBPF<'_>, casp: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(idx) = matching_entry_index(package, casp) else {
        return Vec::new();
    };
    let data = package.files[idx].data();
    if data.len() < 9 {
        return Vec::new();
    }

    let Some(rel_tgi_pos) = read_le_i32(data, 4) else {
        return Vec::new();
    };
    if rel_tgi_pos < 0 {
        return Vec::new();
    }
    let tgi_pos = rel_tgi_pos as usize + 8;
    if tgi_pos >= data.len() {
        return Vec::new();
    }

    let count = data[tgi_pos] as usize;
    let mut cursor = tgi_pos + 1;
    let mut found = Vec::new();
    let allowed = [
        TYPE_XML,
        TYPE_BBLN,
        TYPE_VPXY,
        TYPE_TXTC,
        TYPE_BOND,
        TYPE_BGEO,
        TYPE_IMG,
        TYPE_IMAG_JPG,
        TYPE_IMAG_PNG,
        TYPE_IMAG_TGA,
    ];

    for _ in 0..count {
        if cursor + 16 > data.len() {
            break;
        }
        let instance = match read_le_u64(data, cursor) {
            Some(v) => v,
            None => break,
        };
        let resource_group = match read_le_u32(data, cursor + 8) {
            Some(v) => v,
            None => break,
        };
        let resource_type = match read_le_u32(data, cursor + 12) {
            Some(v) => v,
            None => break,
        };
        cursor += 16;

        if !allowed.contains(&resource_type) {
            continue;
        }

        let parts = ResourceKeyParts {
            resource_type,
            resource_group,
            instance,
        };
        if matching_entry_index(package, parts).is_some() {
            found.push(parts);
        }
    }

    found.extend(textual_key_refs_from_data(package, data, &allowed));

    let mut dedup = HashSet::new();
    found.into_iter().filter(|p| dedup.insert(*p)).collect()
}

fn vpxy_direct_refs(package: &DBPF<'_>, vpxy: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(idx) = matching_entry_index(package, vpxy) else {
        return Vec::new();
    };
    let data = package.files[idx].data();

    let mut found = Vec::new();
    let allowed = [
        TYPE_MODL, TYPE_KEY, TYPE_MLOD, TYPE_GEOM, TYPE_MTST, TYPE_XML, TYPE_TXTC, TYPE_BONE,
        TYPE_RSLT, TYPE_FTPT, TYPE_LITE, TYPE_RIG,
    ];

    // VPXY carries a TGIBlockList that explicitly points to the BONE/GEOM chain.
    // Prefer that structured list before any looser binary scan.
    for parts in parse_trailing_tgi_block_list(data, &[TYPE_BONE, TYPE_GEOM]) {
        if allowed.contains(&parts.resource_type) && matching_entry_index(package, parts).is_some()
        {
            found.push(parts);
        }
    }

    if found.is_empty() {
        found.extend(tgi_refs_from_data(package, data, &allowed));
    }
    found.extend(textual_key_refs_from_data(package, data, &allowed));
    found.extend(scan_existing_instances_from_bytes(package, data, &allowed));

    let mut dedup = HashSet::new();
    found.into_iter().filter(|p| dedup.insert(*p)).collect()
}

fn modl_direct_refs(package: &DBPF<'_>, modl: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(idx) = matching_entry_index(package, modl) else {
        return Vec::new();
    };
    let data = package.files[idx].data();
    let allowed = [
        TYPE_KEY,
        TYPE_MLOD,
        TYPE_GEOM,
        TYPE_TXTC,
        TYPE_BONE,
        TYPE_XML,
        TYPE_RSLT,
        TYPE_FTPT,
        TYPE_LITE,
        TYPE_RIG,
        TYPE_IMG,
        TYPE_IMAG_JPG,
        TYPE_IMAG_PNG,
        TYPE_IMAG_TGA,
    ];
    let mut found = tgi_refs_from_data(package, data, &allowed);
    found.extend(textual_key_refs_from_data(package, data, &allowed));
    found.extend(scan_existing_instances_from_bytes(package, data, &allowed));
    let mut dedup = HashSet::new();
    found.into_iter().filter(|p| dedup.insert(*p)).collect()
}

fn mlod_direct_refs(package: &DBPF<'_>, mlod: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(idx) = matching_entry_index(package, mlod) else {
        return Vec::new();
    };
    let data = package.files[idx].data();
    let allowed = [
        TYPE_GEOM,
        TYPE_TXTC,
        TYPE_BONE,
        TYPE_XML,
        TYPE_RSLT,
        TYPE_FTPT,
        TYPE_LITE,
        TYPE_RIG,
        TYPE_IMG,
        TYPE_IMAG_JPG,
        TYPE_IMAG_PNG,
        TYPE_IMAG_TGA,
    ];
    let mut found = tgi_refs_from_data(package, data, &allowed);
    found.extend(textual_key_refs_from_data(package, data, &allowed));
    found.extend(scan_existing_instances_from_bytes(package, data, &allowed));
    let mut dedup = HashSet::new();
    found.into_iter().filter(|p| dedup.insert(*p)).collect()
}

fn geom_direct_refs(package: &DBPF<'_>, geom: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(idx) = matching_entry_index(package, geom) else {
        return Vec::new();
    };
    let data = package.files[idx].data();
    let allowed = [
        TYPE_TXTC,
        TYPE_BONE,
        TYPE_IMG,
        TYPE_IMAG_JPG,
        TYPE_IMAG_PNG,
        TYPE_IMAG_TGA,
    ];
    tgi_refs_from_data(package, data, &allowed)
}

fn txtc_direct_refs(package: &DBPF<'_>, txtc: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(idx) = matching_entry_index(package, txtc) else {
        return Vec::new();
    };
    let data = package.files[idx].data();
    let allowed = [
        TYPE_XML,
        TYPE_IMG,
        TYPE_IMAG_JPG,
        TYPE_IMAG_PNG,
        TYPE_IMAG_TGA,
    ];
    let mut found = tgi_refs_from_data(package, data, &allowed);
    found.extend(textual_key_refs_from_data(package, data, &allowed));
    found.extend(scan_existing_instances_from_bytes(package, data, &allowed));
    let mut dedup = HashSet::new();
    found.into_iter().filter(|p| dedup.insert(*p)).collect()
}

fn xml_direct_refs(package: &DBPF<'_>, xml: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(idx) = matching_entry_index(package, xml) else {
        return Vec::new();
    };
    let data = package.files[idx].data();
    let allowed = [
        TYPE_XML,
        TYPE_TXTC,
        TYPE_IMG,
        TYPE_IMAG_JPG,
        TYPE_IMAG_PNG,
        TYPE_IMAG_TGA,
    ];

    let mut found = tgi_refs_from_data(package, data, &allowed);
    found.extend(textual_key_refs_from_data(package, data, &allowed));
    found.extend(scan_existing_instances_from_bytes(package, data, &allowed));
    if let Some(icon) = manifest_icon_ref(package, xml) {
        found.push(icon);
    }

    let mut dedup = HashSet::new();
    found.into_iter().filter(|p| dedup.insert(*p)).collect()
}

fn bbln_direct_refs(package: &DBPF<'_>, bbln: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(idx) = matching_entry_index(package, bbln) else {
        return Vec::new();
    };
    let data = package.files[idx].data();
    let allowed = [TYPE_BGEO];
    tgi_refs_from_data(package, data, &allowed)
}

fn scan_existing_instances_from_bytes(
    package: &DBPF<'_>,
    data: &[u8],
    allowed: &[u32],
) -> Vec<ResourceKeyParts> {
    if data.len() < 8 || allowed.is_empty() {
        return Vec::new();
    }

    // Previous implementation searched every byte of the payload separately
    // for each resource in the merged: O(resources * payload_length).
    // Look up each 8-byte window in the indexed DBPF instances instead.
    // Only actual matches are stored, so random binary data cannot trigger
    // an unbounded allocation.
    let mut matched_indices: HashSet<usize> = HashSet::new();
    for window in data.windows(8) {
        let instance = u64::from_le_bytes(window.try_into().expect("8-byte window"));
        for &idx in package.entries_for_instance(instance).iter() {
            if let Some(entry) = package.files.get(idx) {
                if allowed.contains(&entry.resource_type) {
                    matched_indices.insert(idx);
                }
            }
        }
    }

    // Preserve the original resource ordering and duplicate-TGI handling.
    let mut seen: HashSet<ResourceKeyParts> = HashSet::new();
    package
        .files
        .iter()
        .enumerate()
        .filter(|(idx, _)| matched_indices.contains(idx))
        .filter_map(|(_, entry)| {
            let parts = ResourceKeyParts {
                resource_type: entry.resource_type,
                resource_group: entry.resource_group,
                instance: entry.instance,
            };
            seen.insert(parts).then_some(parts)
        })
        .collect()
}

fn objd_direct_refs(package: &DBPF<'_>, objd: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(idx) = matching_entry_index(package, objd) else {
        return Vec::new();
    };
    let data = package.files[idx].data();
    let allowed = [
        TYPE_OBJK,
        TYPE_VPXY,
        TYPE_XML,
        TYPE_RSLT,
        TYPE_FTPT,
        TYPE_LITE,
        TYPE_RIG,
        TYPE_IMG,
        TYPE_IMAG_JPG,
        TYPE_IMAG_PNG,
        TYPE_IMAG_TGA,
    ];

    let mut found = tgi_refs_from_data(package, data, &allowed);
    found.extend(textual_key_refs_from_data(package, data, &allowed));
    found.extend(scan_existing_instances_from_bytes(package, data, &allowed));

    let mut dedup = HashSet::new();
    found.into_iter().filter(|p| dedup.insert(*p)).collect()
}

fn objk_direct_refs(package: &DBPF<'_>, objk: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(idx) = matching_entry_index(package, objk) else {
        return Vec::new();
    };
    let data = package.files[idx].data();
    let allowed = [
        TYPE_VPXY,
        TYPE_XML,
        TYPE_RSLT,
        TYPE_FTPT,
        TYPE_LITE,
        TYPE_RIG,
        TYPE_MODL,
        TYPE_MLOD,
        TYPE_GEOM,
        TYPE_TXTC,
        TYPE_IMG,
        TYPE_IMAG_JPG,
        TYPE_IMAG_PNG,
        TYPE_IMAG_TGA,
    ];

    let mut found = tgi_refs_from_data(package, data, &allowed);
    found.extend(textual_key_refs_from_data(package, data, &allowed));
    found.extend(scan_existing_instances_from_bytes(package, data, &allowed));

    let mut dedup = HashSet::new();
    found.into_iter().filter(|p| dedup.insert(*p)).collect()
}

fn object_seed_refs(package: &DBPF<'_>, seed: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(idx) = matching_entry_index(package, seed) else {
        return Vec::new();
    };
    let data = package.files[idx].data();
    let allowed = [
        TYPE_OBJK,
        TYPE_VPXY,
        TYPE_MODL,
        TYPE_MLOD,
        TYPE_GEOM,
        TYPE_TXTC,
        TYPE_XML,
        TYPE_MTST,
        TYPE_RSLT,
        TYPE_FTPT,
        TYPE_LITE,
        TYPE_RIG,
        TYPE_IMG,
        TYPE_IMAG_JPG,
        TYPE_IMAG_PNG,
        TYPE_IMAG_TGA,
    ];

    let mut found = tgi_refs_from_data(package, data, &allowed);
    found.extend(textual_key_refs_from_data(package, data, &allowed));
    found.extend(scan_existing_instances_from_bytes(package, data, &allowed));

    let mut dedup = HashSet::new();
    found.into_iter().filter(|p| dedup.insert(*p)).collect()
}

fn object_stbl_refs(package: &DBPF<'_>, objd_instance: u64) -> Vec<ResourceKeyParts> {
    let suffix = (objd_instance & 0xFFFF_FFFF) as u32 as u64;
    package
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_STBL)
        .filter(|entry| (entry.instance & 0xFFFF_FFFF) == suffix)
        .map(|entry| ResourceKeyParts {
            resource_type: entry.resource_type,
            resource_group: entry.resource_group,
            instance: entry.instance,
        })
        .collect()
}

fn object_group_members(package: &DBPF<'_>, objd: ResourceKeyParts) -> Vec<ResourceKeyParts> {
    let Some(entry) = package.files.iter().find(|entry| {
        entry.resource_type == objd.resource_type
            && entry.resource_group == objd.resource_group
            && entry.instance == objd.instance
    }) else {
        return Vec::new();
    };

    let mut found: HashSet<ResourceKeyParts> = HashSet::new();
    let mut vpxy_instances: HashSet<u64> = HashSet::new();
    let mut modl_instances: HashSet<u64> = HashSet::new();

    let objd_parts = ResourceKeyParts {
        resource_type: entry.resource_type,
        resource_group: entry.resource_group,
        instance: entry.instance,
    };
    found.insert(objd_parts);

    for dep in objd_direct_refs(package, objd_parts) {
        if dep.resource_type == TYPE_VPXY {
            vpxy_instances.insert(dep.instance);
        }
        if dep.resource_type == TYPE_MODL {
            modl_instances.insert(dep.instance);
        }
        found.insert(dep);

        for companion in same_instance_companions(package, dep, false) {
            if companion.resource_type == TYPE_VPXY {
                vpxy_instances.insert(companion.instance);
            }
            if companion.resource_type == TYPE_MODL {
                modl_instances.insert(companion.instance);
            }
            found.insert(companion);
        }
    }

    for candidate in package
        .files
        .iter()
        .filter(|e| e.resource_type == TYPE_OBJK && e.instance == objd.instance)
    {
        let objk_parts = ResourceKeyParts {
            resource_type: candidate.resource_type,
            resource_group: candidate.resource_group,
            instance: candidate.instance,
        };
        found.insert(objk_parts);

        for dep in objk_direct_refs(package, objk_parts) {
            if dep.resource_type == TYPE_VPXY {
                vpxy_instances.insert(dep.instance);
            }
            if dep.resource_type == TYPE_MODL {
                modl_instances.insert(dep.instance);
            }
            found.insert(dep);

            for companion in same_instance_companions(package, dep, false) {
                if companion.resource_type == TYPE_VPXY {
                    vpxy_instances.insert(companion.instance);
                }
                if companion.resource_type == TYPE_MODL {
                    modl_instances.insert(companion.instance);
                }
                found.insert(companion);
            }
        }
    }

    for candidate in package
        .files
        .iter()
        .filter(|e| e.resource_type == TYPE_VPXY && e.instance == objd.instance)
    {
        let parts = ResourceKeyParts {
            resource_type: candidate.resource_type,
            resource_group: candidate.resource_group,
            instance: candidate.instance,
        };
        found.insert(parts);
        vpxy_instances.insert(parts.instance);
    }

    let vpxy_parts: Vec<ResourceKeyParts> = package
        .files
        .iter()
        .filter(|e| e.resource_type == TYPE_VPXY && vpxy_instances.contains(&e.instance))
        .map(|e| ResourceKeyParts {
            resource_type: e.resource_type,
            resource_group: e.resource_group,
            instance: e.instance,
        })
        .collect();

    for vpxy in vpxy_parts {
        for dep in vpxy_direct_refs(package, vpxy) {
            if dep.resource_type == TYPE_MODL {
                modl_instances.insert(dep.instance);
            }
            found.insert(dep);
            for companion in same_instance_companions(package, dep, false) {
                if companion.resource_type == TYPE_MODL {
                    modl_instances.insert(companion.instance);
                }
                found.insert(companion);
            }
        }
    }

    let modl_parts: Vec<ResourceKeyParts> = package
        .files
        .iter()
        .filter(|e| e.resource_type == TYPE_MODL && modl_instances.contains(&e.instance))
        .map(|e| ResourceKeyParts {
            resource_type: e.resource_type,
            resource_group: e.resource_group,
            instance: e.instance,
        })
        .collect();

    for modl in modl_parts {
        for dep in modl_direct_refs(package, modl) {
            found.insert(dep);
            for companion in same_instance_companions(package, dep, false) {
                found.insert(companion);
            }
        }
    }

    // Final broad sweep from the object closure to catch auxiliaries that are only
    // referenced textually or through looser TGI chains in object resources.
    let seeds: Vec<ResourceKeyParts> = found.iter().copied().collect();
    for seed in seeds {
        match seed.resource_type {
            TYPE_OBJD | TYPE_OBJK | TYPE_VPXY | TYPE_MODL | TYPE_MLOD | TYPE_XML | TYPE_TXTC => {
                for dep in object_seed_refs(package, seed) {
                    found.insert(dep);
                    for companion in same_instance_companions(package, dep, false) {
                        found.insert(companion);
                    }
                }
            }
            _ => {}
        }
    }

    // Same-instance XML/TXTC companions commonly belong to the selected object closure.
    let anchor_instances: HashSet<u64> = found.iter().map(|p| p.instance).collect();
    for entry in package.files.iter().filter(|e| {
        (e.resource_type == TYPE_XML || e.resource_type == TYPE_TXTC)
            && anchor_instances.contains(&e.instance)
    }) {
        found.insert(ResourceKeyParts {
            resource_type: entry.resource_type,
            resource_group: entry.resource_group,
            instance: entry.instance,
        });
    }

    // Keep package/global manifest XML when present; pull ICON only if that manifest points to it.
    for entry in package
        .files
        .iter()
        .filter(|e| e.resource_type == TYPE_XML && e.instance == 0)
    {
        let parts = ResourceKeyParts {
            resource_type: entry.resource_type,
            resource_group: entry.resource_group,
            instance: entry.instance,
        };
        found.insert(parts);
    }

    let xml_parts: Vec<ResourceKeyParts> = found
        .iter()
        .copied()
        .filter(|p| p.resource_type == TYPE_XML)
        .collect();
    let mut found_icon = false;
    for xml in xml_parts {
        if let Some(icon) = manifest_icon_ref(package, xml) {
            found.insert(icon);
            found_icon = true;
        }
    }
    if !found_icon {
        if let Some(icon) = object_unique_icon_ref(package) {
            found.insert(icon);
        }
    }

    for part in object_stbl_refs(package, objd.instance) {
        found.insert(part);
    }

    found.into_iter().collect()
}

fn collect_clone_keys(
    package: &DBPF<'_>,
    base_keys: &HashSet<String>,
    include_thumbnails: bool,
) -> Result<HashSet<String>, String> {
    let name_map = package_resource_names(package);
    let mut resolved = HashSet::new();
    let mut queue = VecDeque::new();

    for key in base_keys {
        let parts = parse_key(key)?;
        enqueue_key(
            package,
            include_thumbnails,
            &mut resolved,
            &mut queue,
            parts,
        );
        match parts.resource_type {
            TYPE_CASP => {
                for part in casp_direct_refs(package, parts) {
                    enqueue_key(package, include_thumbnails, &mut resolved, &mut queue, part);
                }
            }
            TYPE_FACE => {
                for part in face_group_members(package, parts, &name_map) {
                    enqueue_key(package, include_thumbnails, &mut resolved, &mut queue, part);
                }
            }
            TYPE_SKINTONE => {
                for part in tone_group_members(package, parts, &name_map) {
                    enqueue_key(package, include_thumbnails, &mut resolved, &mut queue, part);
                }
            }
            TYPE_OBJD => {
                for part in object_group_members(package, parts) {
                    enqueue_key(package, include_thumbnails, &mut resolved, &mut queue, part);
                }
            }
            _ => {}
        }
    }

    while let Some(current) = queue.pop_front() {
        let discovered = match current.resource_type {
            TYPE_CASP => casp_direct_refs(package, current),
            TYPE_FACE => face_group_members(package, current, &name_map),
            TYPE_SKINTONE => tone_group_members(package, current, &name_map),
            TYPE_OBJD => object_group_members(package, current),
            TYPE_OBJK => objk_direct_refs(package, current),
            TYPE_VPXY => vpxy_direct_refs(package, current),
            TYPE_MODL => modl_direct_refs(package, current),
            TYPE_MLOD => mlod_direct_refs(package, current),
            TYPE_GEOM => geom_direct_refs(package, current),
            TYPE_TXTC => txtc_direct_refs(package, current),
            TYPE_XML => xml_direct_refs(package, current),
            TYPE_BBLN => bbln_direct_refs(package, current),
            _ => Vec::new(),
        };

        for part in discovered {
            if part == current {
                continue;
            }
            enqueue_key(package, include_thumbnails, &mut resolved, &mut queue, part);
        }
    }

    Ok(resolved)
}

fn expand_selection_for_export(
    package: &DBPF<'_>,
    base_keys: &HashSet<String>,
    include_thumbnails: bool,
) -> Result<HashSet<String>, String> {
    let name_map = package_resource_names(package);
    let mut selected = expand_selected_for_tones(package, base_keys, &name_map);
    selected = expand_selected_for_faces(package, &selected, &name_map);
    let extra = collect_clone_keys(package, &selected, include_thumbnails)?;
    selected.extend(extra);
    Ok(selected)
}

fn selection_output_stem(package: &DBPF<'_>, base_key: &str) -> String {
    let name_map = package_resource_names(package);
    let expanded_parts: Vec<&str> = base_key
        .split("||")
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect();

    if expanded_parts.len() > 1 {
        let parsed: Vec<ResourceKeyParts> = expanded_parts
            .iter()
            .filter_map(|part| parse_key(part).ok())
            .collect();
        if let Some(first) = parsed.first().copied() {
            if first.resource_type == TYPE_SKINTONE {
                if let Some(entry) = package.files.iter().find(|entry| {
                    entry.resource_type == first.resource_type
                        && entry.resource_group == first.resource_group
                        && entry.instance == first.instance
                }) {
                    let label = tone_display_name(entry, &name_map);
                    if !label.trim().is_empty() {
                        return sanitize_file_name(label.trim());
                    }
                }
            }
            if first.resource_type == TYPE_CASP {
                if let Some(entry) = package.files.iter().find(|entry| {
                    entry.resource_type == first.resource_type
                        && entry.resource_group == first.resource_group
                        && entry.instance == first.instance
                }) {
                    let label = object_display_label(package, entry, &name_map);
                    if is_bodyhair_casp(entry) {
                        return sanitize_file_name(&format!(
                            "{}-BodyHair",
                            normalized_bodyhair_name(&label)
                        ));
                    }
                }
            }
            if first.resource_type == TYPE_FACE {
                if let Some(entry) = package.files.iter().find(|entry| {
                    entry.resource_type == first.resource_type
                        && entry.resource_group == first.resource_group
                        && entry.instance == first.instance
                }) {
                    let label = normalized_face_name(&resource_label(entry, &name_map));
                    if !label.trim().is_empty() {
                        return sanitize_file_name(label.trim());
                    }
                }
            }
        }
    }

    if let Ok(parts) = parse_key(first_compound_key(base_key)) {
        if let Some(entry) = package.files.iter().find(|entry| {
            entry.resource_type == parts.resource_type
                && entry.resource_group == parts.resource_group
                && entry.instance == parts.instance
        }) {
            let label = if parts.resource_type == TYPE_SKINTONE {
                tone_display_name(entry, &name_map)
            } else {
                object_display_label(package, entry, &name_map)
            };
            let trimmed = label.trim();
            if !trimmed.is_empty() {
                return sanitize_file_name(trimmed);
            }
        }
        return sanitize_file_name(&format!(
            "{}-{:016X}",
            kind_from_type(parts.resource_type),
            parts.instance
        ));
    }
    sanitize_file_name("resource")
}

fn clone_package_file_name(package: &DBPF<'_>, base_key: &str) -> String {
    format!("{}.package", selection_output_stem(package, base_key))
}


fn read_raw_writable_entry(
    source_file: &mut File,
    entry: &WritableEntry,
) -> Result<Vec<u8>, String> {
    source_file
        .seek(SeekFrom::Start(entry.chunk_offset as u64))
        .map_err(|e| e.to_string())?;
    let mut raw = vec![0u8; entry.file_size as usize];
    source_file
        .read_exact(&mut raw)
        .map_err(|e| e.to_string())?;
    Ok(raw)
}

fn create_clone_package_from_loaded(
    core_package: &DBPF<'_>,
    source_package: &WritablePackage,
    source_file: &mut File,
    selected_keys: &[String],
    include_thumbnails: bool,
    enable_compression: bool,
    clone_path: &Path,
) -> Result<(String, usize), String> {
    let selected: HashSet<String> = selected_keys.iter().cloned().collect();
    let mut clone_keys = expand_selection_for_export(core_package, &selected, include_thumbnails)?;
    clone_keys.retain(|key| {
        parse_key(key)
            .map(|parts| {
                !is_manifest_tgi(parts.resource_type, parts.resource_group, parts.instance)
            })
            .unwrap_or(true)
    });

    if let Some(parent) = clone_path.parent() {
        create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut out_pkg =
        WritablePackage::new(clone_path, enable_compression).map_err(|e| e.to_string())?;
    let mut out_f = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&out_pkg.path)
        .map_err(|e| e.to_string())?;
    out_f
        .seek(SeekFrom::Start(out_pkg.index_position as u64))
        .map_err(|e| e.to_string())?;

    let filtered_key_data = if has_type_key(&clone_keys) {
        Some(build_filtered_key_data(core_package, &clone_keys))
    } else {
        None
    };

    let mut count = 0usize;
    for entry in &source_package.entries {
        let key = key_string_from_writable(entry);
        if !clone_keys.contains(&key)
            || entry.type_id == TYPE_KEY
            || is_manifest_tgi(entry.type_id, entry.group, entry.instance)
        {
            continue;
        }

        let raw = read_raw_writable_entry(source_file, entry)?;
        let chunk_offset = out_f.stream_position().map_err(|e| e.to_string())? as u32;
        out_f.write_all(&raw).map_err(|e| e.to_string())?;
        out_pkg.entries.push(WritableEntry {
            type_id: entry.type_id,
            group: entry.group,
            id1: entry.id1,
            id2: entry.id2,
            instance: entry.instance,
            chunk_offset,
            file_size: entry.file_size,
            mem_size: entry.mem_size,
            compressed: entry.compressed,
            unknown2: entry.unknown2,
        });
        count += 1;
    }

    if let Some(raw) = filtered_key_data.filter(|raw| !raw.is_empty()) {
        if let Some(template) = source_package
            .entries
            .iter()
            .find(|entry| entry.type_id == TYPE_KEY)
        {
            let chunk_offset = out_f.stream_position().map_err(|e| e.to_string())? as u32;
            out_f.write_all(&raw).map_err(|e| e.to_string())?;
            out_pkg.entries.push(WritableEntry {
                type_id: template.type_id,
                group: template.group,
                id1: template.id1,
                id2: template.id2,
                instance: template.instance,
                chunk_offset,
                file_size: raw.len() as u32,
                mem_size: raw.len() as u32,
                compressed: 0,
                unknown2: template.unknown2,
            });
            count += 1;
        }
    }

    out_pkg.index_position = out_f.stream_position().map_err(|e| e.to_string())? as u32;
    out_pkg
        .write_index_and_header()
        .map_err(|e| e.to_string())?;
    Ok((clone_path.display().to_string(), count))
}

fn create_clone_package_single(
    payload: &ExportSelectionPayload,
    clone_path: &Path,
) -> Result<(String, usize), String> {
    let package_bytes = read_dbpf_bytes(&payload.package_path)?;
    let core_package =
        DBPF::new(&package_bytes).map_err(|e| format!("Invalid DBPF container: {e:?}"))?;
    let source_package = WritablePackage::load(&payload.package_path).map_err(|e| e.to_string())?;
    let mut source_file = File::open(&payload.package_path).map_err(|e| e.to_string())?;

    create_clone_package_from_loaded(
        &core_package,
        &source_package,
        &mut source_file,
        &payload.selected_keys,
        payload.include_thumbnails,
        payload.enable_compression,
        clone_path,
    )
}


fn create_clone_package(payload: &ExportSelectionPayload) -> Result<(String, usize), String> {
    let destination_dir = PathBuf::from(&payload.destination_folder);
    create_dir_all(&destination_dir).map_err(|e| e.to_string())?;

    if payload.selected_keys.len() <= 1 {
        let clone_path = if let Some(key) = payload.selected_keys.first() {
            let mmap = open_package(&payload.package_path)?;
            let package = parse_package(&mmap)?;
            destination_dir.join(clone_package_file_name(&package, key))
        } else {
            destination_dir.join(format!(
                "{}-clone.package",
                export_folder_name(&payload.package_path)
            ))
        };
        return create_clone_package_single(payload, &clone_path);
    }

    let batch_root = multi_export_root(&payload.destination_folder, &payload.package_path);
    create_dir_all(&batch_root).map_err(|e| e.to_string())?;

    let mmap = open_package(&payload.package_path)?;
    let package = parse_package(&mmap)?;
    let mut total_count = 0usize;
    for key in &payload.selected_keys {
        let clone_path = batch_root.join(clone_package_file_name(&package, key));
        let single_payload = ExportSelectionPayload {
            package_path: payload.package_path.clone(),
            destination_folder: payload.destination_folder.clone(),
            selected_keys: vec![key.clone()],
            include_thumbnails: payload.include_thumbnails,
            enable_compression: payload.enable_compression,
            create_clone_package: true,
        };
        let (_path, count) = create_clone_package_single(&single_payload, &clone_path)?;
        total_count += count;
    }

    Ok((batch_root.display().to_string(), total_count))
}


fn emit_progress(app: &AppHandle, progress: u8, message: impl Into<String>) {
    let _ = app.emit(
        "verify-progress",
        ProgressPayload {
            progress,
            message: message.into(),
            processed: 0,
            total: 0,
        },
    );
}

/// Progress tied to a running package count, like S3CC Manager. The percentage
/// is derived from processed/total so the bar advances smoothly.
fn emit_scan_progress(app: &AppHandle, processed: usize, total: usize, message: impl Into<String>) {
    let progress = if total == 0 {
        0
    } else {
        ((processed.min(total) as f64 / total as f64) * 100.0).round() as u8
    };
    let _ = app.emit(
        "verify-progress",
        ProgressPayload {
            progress,
            message: message.into(),
            processed,
            total,
        },
    );
}

fn normalized_path_key(path: &Path) -> String {
    let value = path.to_string_lossy().to_string();
    #[cfg(windows)]
    {
        value.to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        value
    }
}

fn path_extension_lower(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
}

fn source_priority(source_type: &str) -> u8 {
    match source_type {
        "mods" => 0,
        "downloads" => 1,
        "dcbackup" => 2,
        "dccache" => 3,
        _ => 10,
    }
}

fn source_is_enabled(payload: &VerifyPayload, source_type: &str) -> bool {
    match source_type {
        "downloads" => payload.downloads_enabled,
        "dcbackup" => payload.dcbackup_enabled,
        "dccache" => payload.dccache_enabled,
        _ => false,
    }
}

fn preferred_candidate(existing: &FoundPackage, candidate: &FoundPackage) -> bool {
    let existing_priority = source_priority(&existing.source_type);
    let candidate_priority = source_priority(&candidate.source_type);
    if candidate_priority != existing_priority {
        return candidate_priority < existing_priority;
    }
    if existing.output_mode != candidate.output_mode {
        return candidate.output_mode == "copy";
    }
    let existing_name = existing.name.to_ascii_lowercase();
    let candidate_name = candidate.name.to_ascii_lowercase();
    candidate_name < existing_name
}

fn is_null_resource_key(parts: ResourceKeyParts) -> bool {
    parts.resource_type == 0 && parts.resource_group == 0 && parts.instance == 0
}

fn is_null_key_string(key: &str) -> bool {
    parse_key(key).map(is_null_resource_key).unwrap_or(false)
}

fn collect_all_package_keys(package: &DBPF<'_>) -> HashSet<String> {
    package
        .files
        .iter()
        .map(key_string)
        .filter(|key| !is_null_key_string(key))
        .collect()
}

fn suppress_saved_sim_merged_candidates(
    candidates: Vec<SavedSimCandidate>,
) -> Vec<SavedSimCandidate> {
    let mut keep = vec![true; candidates.len()];

    for (merged_idx, merged) in candidates.iter().enumerate() {
        if merged.matched_keys.is_empty() {
            keep[merged_idx] = false;
            continue;
        }

        let mut covering_children = 0usize;
        let mut covered_matches = HashSet::new();

        for (child_idx, child) in candidates.iter().enumerate() {
            if child_idx == merged_idx
                || child.all_keys.len() >= merged.all_keys.len()
                || !child.all_keys.is_subset(&merged.all_keys)
                || child.matched_keys.is_empty()
            {
                continue;
            }

            covering_children += 1;
            covered_matches.extend(child.matched_keys.iter().cloned());
        }

        if covering_children >= 2 && merged.matched_keys.is_subset(&covered_matches) {
            keep[merged_idx] = false;
        }
    }

    candidates
        .into_iter()
        .enumerate()
        .filter_map(|(idx, candidate)| keep[idx].then_some(candidate))
        .collect()
}

fn detect_sims3_sources_inner(app: &AppHandle, root_hint: Option<&str>) -> Sims3SourcesResult {
    let root = match crate::game_paths::resolve_root(app, root_hint) {
        Ok(root) => root,
        Err(message) => {
            return Sims3SourcesResult {
                root_folder: None,
                downloads_folder: None,
                dcbackup_folder: None,
                dccache_folder: None,
                downloads_available: false,
                dcbackup_available: false,
                dccache_available: false,
                message: Some(message),
            };
        }
    };
    let downloads = root.join("Downloads");
    let dcbackup = root.join("DCBackup");
    let dccache = root.join("DCCache");
    Sims3SourcesResult {
        root_folder: Some(root.display().to_string()),
        downloads_folder: Some(downloads.display().to_string()),
        dcbackup_folder: Some(dcbackup.display().to_string()),
        dccache_folder: Some(dccache.display().to_string()),
        downloads_available: downloads.is_dir(),
        dcbackup_available: dcbackup.is_dir(),
        dccache_available: dccache.is_dir(),
        message: None,
    }
}

fn parse_sim_reskey(value: &str) -> Option<SavedSimManifestKey> {
    let mut parts = value.trim().split(':');
    let dependency_index = parts.next()?.trim().parse::<usize>().ok()?;
    let resource_type = u32::from_str_radix(parts.next()?.trim(), 16).ok()?;
    let resource_group = u32::from_str_radix(parts.next()?.trim(), 16).ok()?;
    let instance = u64::from_str_radix(parts.next()?.trim(), 16).ok()?;

    if parts.next().is_some() {
        return None;
    }

    Some(SavedSimManifestKey {
        dependency_index,
        key: key_string_from_parts(ResourceKeyParts {
            resource_type,
            resource_group,
            instance,
        }),
    })
}

fn collect_sim_manifest_keys(manifest: &str) -> Vec<SavedSimManifestKey> {
    let mut keys = Vec::new();
    let mut remaining = manifest;
    const OPEN: &str = "<reskey>";
    const CLOSE: &str = "</reskey>";

    while let Some(open_pos) = remaining.find(OPEN) {
        let value_start = open_pos + OPEN.len();
        let after_open = &remaining[value_start..];
        let Some(close_pos) = after_open.find(CLOSE) else {
            break;
        };

        if let Some(parts) = parse_sim_reskey(&after_open[..close_pos]) {
            keys.push(parts);
        }

        remaining = &after_open[close_pos + CLOSE.len()..];
    }

    keys
}

fn first_tag_value<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let rest = &xml[start..];
    let end = rest.find(&close)?;
    Some(rest[..end].trim())
}

fn dependency_package_ids(manifest: &str) -> Vec<&str> {
    const OPEN: &str = "<dependencylist>";
    const CLOSE: &str = "</dependencylist>";

    let Some(start) = manifest.find(OPEN).map(|pos| pos + OPEN.len()) else {
        return Vec::new();
    };
    let Some(end_rel) = manifest[start..].find(CLOSE) else {
        return Vec::new();
    };
    let dependency_xml = &manifest[start..start + end_rel];

    let mut ids = Vec::new();
    let mut remaining = dependency_xml;
    const PACKAGE_OPEN: &str = "<packageid>";
    const PACKAGE_CLOSE: &str = "</packageid>";

    while let Some(open_pos) = remaining.find(PACKAGE_OPEN) {
        let value_start = open_pos + PACKAGE_OPEN.len();
        let after_open = &remaining[value_start..];
        let Some(close_pos) = after_open.find(PACKAGE_CLOSE) else {
            break;
        };

        let value = after_open[..close_pos].trim();
        if !value.is_empty() {
            ids.push(value);
        }

        remaining = &after_open[close_pos + PACKAGE_CLOSE.len()..];
    }

    ids
}

fn collect_sim_owned_dependency_keys(manifest: &str) -> Result<HashSet<String>, String> {
    let own_package_id = first_tag_value(manifest, "packageid")
        .ok_or_else(|| "The .sim manifest does not contain a packageid.".to_string())?;

    let dependency_ids = dependency_package_ids(manifest);
    let own_dependency_index = dependency_ids
        .iter()
        .position(|package_id| package_id.eq_ignore_ascii_case(own_package_id))
        .ok_or_else(|| {
            "The .sim manifest packageid was not found in its dependencylist.".to_string()
        })?;

    let keys = collect_sim_manifest_keys(manifest)
        .into_iter()
        .filter(|manifest_key| manifest_key.dependency_index == own_dependency_index)
        .map(|manifest_key| manifest_key.key)
        .filter(|key| !is_null_key_string(key))
        .filter(|key| {
            parse_key(key)
                .map(|parts| {
                    matches!(
                        parts.resource_type,
                        TYPE_CASP | TYPE_FACE | TYPE_SKINTONE | TYPE_OBJD | TYPE_XML
                    )
                })
                .unwrap_or(false)
        })
        .collect::<HashSet<_>>();

    if keys.is_empty() {
        return Err(
            "The .sim manifest does not contain ResourceKeys for its own dependency group."
                .to_string(),
        );
    }

    Ok(keys)
}

impl SimReader {
    fn resource_keys(path: &Path) -> Result<HashSet<String>, String> {
        let mem = File::open(path)
            .and_then(|file| unsafe { Mmap::map(&file) })
            .map_err(|e| format!("Could not open the .sim file: {e}"))?;
        let sim = DBPF::new(&mem).map_err(|e| format!("Invalid .sim file: {e:?}"))?;

        let manifest_entry = sim
            .files
            .iter()
            .find(|entry| entry.resource_type == ResourceType::XMLManifest.to_u32().unwrap());

        let Some(manifest_entry) = manifest_entry else {
            return collect_sim_simo_fallback_keys(&sim);
        };

        let manifest = std::str::from_utf8(manifest_entry.data())
            .map_err(|_| "The .sim XML manifest is not valid UTF-8.".to_string())?;
        collect_sim_owned_dependency_keys(manifest)
    }

    fn usage_data(path: &Path) -> Result<InputUsageData, String> {
        let keys = Self::resource_keys(path)?;
        let sim_name = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .filter(|stem| !stem.trim().is_empty())
            .map(|stem| sanitize_file_name(&stem))
            .unwrap_or_else(|| "Sim".to_string());
        let sim_id = stable_name_id(&sim_name);
        let context = UsageContext::Sim {
            sim_id,
            sim_name,
            household_id: None,
            household_name: None,
            is_npc: false,
        };
        let usage = keys
            .iter()
            .cloned()
            .map(|key| UsageReference {
                key,
                context: context.clone(),
            })
            .collect();
        Ok(InputUsageData {
            all_keys: keys,
            usage,
        })
    }
}

fn simo_table_keys(data: &[u8], table_offset: usize, header: usize) -> Option<HashSet<String>> {
    let count = if header == 2 {
        u16::from_le_bytes(data.get(table_offset..table_offset + 2)?.try_into().ok()?) as usize
    } else {
        *data.get(table_offset)? as usize
    };
    let entries_start = table_offset.checked_add(header)?;
    let table_end = entries_start.checked_add(count.checked_mul(16)?)?;
    if table_end > data.len() {
        return None;
    }
    let mut keys = HashSet::new();
    for index in 0..count {
        let offset = entries_start + index * 16;
        let parts = ResourceKeyParts {
            instance: read_le_u64(data, offset)?,
            resource_group: read_le_u32(data, offset + 8)?,
            resource_type: read_le_u32(data, offset + 12)?,
        };
        if matches!(
            parts.resource_type,
            TYPE_CASP | TYPE_FACE | TYPE_SKINTONE | TYPE_PATTERN
        ) && !is_null_resource_key(parts)
        {
            keys.insert(key_string_from_parts(parts));
        }
    }
    Some(keys)
}

fn scan_simo_legacy_keys(data: &[u8]) -> HashSet<String> {
    // Pre-0x08 SIMO resources have no offset table: CASP keys are stored
    // inline type-first, skin/hair keys instance-first. Scan both orders;
    // a 32-bit type match inside outfit data is a strong signal on its own.
    let mut keys = collect_type_first_reference_keys_for_types(
        data,
        &[TYPE_CASP, TYPE_FACE, TYPE_SKINTONE, TYPE_PATTERN],
    );
    for window in data.windows(16) {
        let resource_type = u32::from_le_bytes(window[12..16].try_into().unwrap());
        if !matches!(
            resource_type,
            TYPE_CASP | TYPE_FACE | TYPE_SKINTONE | TYPE_PATTERN
        ) {
            continue;
        }
        let parts = ResourceKeyParts {
            resource_type,
            resource_group: u32::from_le_bytes(window[8..12].try_into().unwrap()),
            instance: u64::from_le_bytes(window[0..8].try_into().unwrap()),
        };
        if !is_null_resource_key(parts) && parts.instance != 0 {
            keys.insert(key_string_from_parts(parts));
        }
    }
    keys
}

fn read_simo_resource_keys(data: &[u8]) -> Result<HashSet<String>, String> {
    // SIMO format: the TGI table count is a BYTE before version 0x15
    // (Island Paradise) and a WORD from 0x15 on. Reading a pre-0x15 table
    // as WORD inflates the count with the first instance byte, the table
    // no longer fits, and the outfit used to be skipped silently.
    let version = read_le_u32(data, 0).unwrap_or(0);
    if version < 0x08 {
        return Ok(scan_simo_legacy_keys(data));
    }
    let table_offset = read_le_u32(data, 4)
        .and_then(|offset| (offset as usize).checked_add(8))
        .ok_or_else(|| "Invalid SIMO resource table offset.".to_string())?;
    let primary_header = if version >= 0x15 { 2 } else { 1 };
    if let Some(keys) = simo_table_keys(data, table_offset, primary_header) {
        return Ok(keys);
    }
    // Tolerate a misreported version before giving up on the outfit.
    let alternate_header = if primary_header == 2 { 1 } else { 2 };
    if let Some(keys) = simo_table_keys(data, table_offset, alternate_header) {
        return Ok(keys);
    }
    let legacy = scan_simo_legacy_keys(data);
    if !legacy.is_empty() {
        return Ok(legacy);
    }
    Err("Truncated SIMO resource table.".to_string())
}

fn collect_sim_simo_fallback_keys(sim: &DBPF<'_>) -> Result<HashSet<String>, String> {
    if sim
        .files
        .iter()
        .all(|entry| entry.resource_type != TYPE_SIME)
    {
        return Err(
            "The .sim file contains neither an XML manifest nor a SIME resource.".to_string(),
        );
    }

    let mut keys = HashSet::new();
    let mut valid_simo_resources = 0usize;
    let mut first_error = None;
    for entry in sim
        .files
        .iter()
        .filter(|entry| entry.resource_type == TYPE_SIMO)
    {
        match read_simo_resource_keys(entry.data()) {
            Ok(simo_keys) => {
                valid_simo_resources += 1;
                keys.extend(simo_keys);
            }
            Err(error) => {
                first_error.get_or_insert(error);
            }
        }
    }

    if valid_simo_resources == 0 {
        return Err(first_error
            .unwrap_or_else(|| "The .sim file has no readable SIMO resource tables.".to_string()));
    }

    remove_official_game_keys(&mut keys)?;
    if keys.is_empty() {
        return Err("The .sim file does not contain custom-content references after official game resources are excluded.".to_string());
    }
    Ok(keys)
}

fn collect_type_first_reference_keys(data: &[u8], resource_type: u32) -> HashSet<String> {
    collect_type_first_reference_keys_for_types(data, &[resource_type])
}

fn collect_type_first_reference_keys_for_types(
    data: &[u8],
    resource_types: &[u32],
) -> HashSet<String> {
    let mut keys = HashSet::new();
    for window in data.windows(16) {
        let found_type = u32::from_le_bytes(window[0..4].try_into().unwrap());
        if !resource_types.contains(&found_type) {
            continue;
        }
        let parts = ResourceKeyParts {
            resource_type: found_type,
            resource_group: u32::from_le_bytes(window[4..8].try_into().unwrap()),
            instance: u64::from_le_bytes(window[8..16].try_into().unwrap()),
        };
        if !is_null_resource_key(parts) && parts.instance != 0 {
            keys.insert(key_string_from_parts(parts));
        }
    }
    keys
}

/// Normalize a reference found in a save container to a seed key. Lot and
/// inventory objects are normally referenced by OBJD, but the catalog key
/// type (OBJK, the type named in the OBJN header) denotes the same object
/// with the same group/instance, so it is folded onto the OBJD seed that
/// the rest of the pipeline (logical items, official filter) understands.
fn normalize_save_reference_parts(parts: ResourceKeyParts) -> Option<String> {
    if is_null_resource_key(parts) || parts.instance == 0 {
        return None;
    }
    if parts.resource_type == TYPE_OBJK {
        return Some(key_string_from_parts(ResourceKeyParts {
            resource_type: TYPE_OBJD,
            ..parts
        }));
    }
    is_save_seed_type(parts.resource_type).then(|| key_string_from_parts(parts))
}

fn collect_save_reference_keys_from_data(data: &[u8]) -> HashSet<String> {
    let mut keys = HashSet::new();
    for window in data.windows(16) {
        let parts = ResourceKeyParts {
            resource_type: u32::from_le_bytes(window[0..4].try_into().unwrap()),
            resource_group: u32::from_le_bytes(window[4..8].try_into().unwrap()),
            instance: u64::from_le_bytes(window[8..16].try_into().unwrap()),
        };
        if let Some(key) = normalize_save_reference_parts(parts) {
            keys.insert(key);
        }
    }
    keys
}

/// REFS (reference store) entries are TGI keys each followed by a word, or
/// by a dword when the flag byte after the version is set. Parsing the
/// table at its real alignment matters: a CAS/world reference store lists
/// CASP/FACE/SKINTONE keys directly (in a CAS save with no ExportDB or
/// Sim records those are the only outfit references), and a free window
/// scan invents shifted keys from instance bytes. Falls back to a window
/// scan for layouts that do not parse.
fn collect_refs_reference_keys(data: &[u8]) -> HashSet<String> {
    let parsed = (|| {
        let version = u16::from_le_bytes(data.get(0..2)?.try_into().ok()?);
        if version < 3 {
            return None;
        }
        let wide = *data.get(2)? != 0;
        let count = read_le_u32(data, 3)? as usize;
        let entry_size = if wide { 20 } else { 18 };
        let table_end = 7usize.checked_add(count.checked_mul(entry_size)?)?;
        // After the table there is a second count (and that many words).
        let tail = data.get(table_end..)?;
        if tail.len() < 4 {
            return None;
        }
        let tail_count = read_le_u32(tail, 0)? as usize;
        if tail.len() != 4 + tail_count.checked_mul(2)? {
            return None;
        }
        let mut keys = HashSet::new();
        for index in 0..count {
            let offset = 7 + index * entry_size;
            let parts = ResourceKeyParts {
                resource_type: read_le_u32(data, offset)?,
                resource_group: read_le_u32(data, offset + 4)?,
                instance: read_le_u64(data, offset + 8)?,
            };
            if let Some(key) = normalize_save_reference_parts(parts) {
                keys.insert(key);
            }
        }
        Some(keys)
    })();
    parsed.unwrap_or_else(|| collect_save_reference_keys_from_data(data))
}

/// OBJS (serialized script state) ends with a TGI table of the resource
/// keys the script objects reference (outfit CASP/SKINTONE keys included).
/// In a CAS save the Sims exist only as script state, so this table and
/// the world REFS are where their CC is referenced from.
fn collect_objs_reference_keys(data: &[u8]) -> HashSet<String> {
    let parsed = (|| {
        let version = read_le_u32(data, 0)?;
        if version < 0x500 || data.get(4..8)? != b"OBJS" {
            return None;
        }
        let table_offset = read_le_u32(data, 24)? as usize;
        let count = read_le_u32(data, table_offset)? as usize;
        let table_end = table_offset
            .checked_add(4)?
            .checked_add(count.checked_mul(16)?)?;
        if table_end > data.len() {
            return None;
        }
        let mut keys = HashSet::new();
        for index in 0..count {
            let offset = table_offset + 4 + index * 16;
            let parts = ResourceKeyParts {
                resource_type: read_le_u32(data, offset)?,
                resource_group: read_le_u32(data, offset + 4)?,
                instance: read_le_u64(data, offset + 8)?,
            };
            if let Some(key) = normalize_save_reference_parts(parts) {
                keys.insert(key);
            }
        }
        Some(keys)
    })();
    parsed.unwrap_or_else(|| collect_save_reference_keys_from_data(data))
}

/// Seed keys referenced by one save container resource, if it is one.
/// OBJN is handled separately: its catalog IDs duplicate the REFS OBJD
/// entries (without their group), so they only add anything for objects
/// REFS does not already cover.
fn save_container_entry_keys(entry: &DBPFEntry<'_>) -> Option<HashSet<String>> {
    match entry.resource_type {
        TYPE_REFS => Some(collect_refs_reference_keys(entry.data())),
        TYPE_OBJS => Some(collect_objs_reference_keys(entry.data())),
        TYPE_INV => Some(collect_save_reference_keys_from_data(entry.data())),
        _ => None,
    }
}

fn collect_objn_catalog_instances(data: &[u8]) -> Vec<u64> {
    let Some(count) = read_le_u32(data, 12).map(|count| count as usize) else {
        return Vec::new();
    };
    if read_le_u32(data, 8) != Some(TYPE_OBJK) {
        return Vec::new();
    }
    let Some(table_end) = 16usize.checked_add(count.saturating_mul(12)) else {
        return Vec::new();
    };
    if table_end > data.len() {
        return Vec::new();
    }
    (0..count)
        .filter_map(|index| read_le_u64(data, 16 + index * 12))
        .filter(|instance| *instance != 0)
        .collect()
}

fn objd_instances_in_keys(keys: &HashSet<String>) -> HashSet<u64> {
    keys.iter()
        .filter_map(|key| parse_key(key).ok())
        .filter(|parts| parts.resource_type == TYPE_OBJD)
        .map(|parts| parts.instance)
        .collect()
}

/// Add OBJN catalog objects that no OBJD reference already covers. The
/// catalog ID carries no group, so emitting it for a covered object would
/// invent a group-0 twin of e.g. a group-flagged official object and
/// survive the official filter as phantom CC.
fn uncovered_objn_catalog_keys(
    instances: &[u64],
    covered_instances: &HashSet<u64>,
) -> HashSet<String> {
    instances
        .iter()
        .filter(|instance| !covered_instances.contains(instance))
        .map(|instance| {
            key_string_from_parts(ResourceKeyParts {
                resource_type: TYPE_OBJD,
                resource_group: 0,
                instance: *instance,
            })
        })
        .collect()
}

/// CAS keys from the world REFS reference store and INV (inventory) are
/// evidence of actual use. Verified against a real CAS save and the same
/// Sims exported to the Library: the world REFS CAS set matched the
/// Library outfits' CASP/FACE/SKINTONE keys 106/107, while the OBJS
/// script-state table named CAS parts none of the Sims wear (its table
/// lists resources script objects reference, e.g. mod parts; in a normal
/// save only 11 of its 80 CAS keys were in the real outfits). So OBJS CAS
/// keys only seed a save when REFS/INV named no CAS part at all. In a
/// played town the world REFS also accumulates dead CAS keys, which is
/// why container CAS keys are only used when no outfit could be read.
fn container_cas_is_evidence_of_use(entry_type: u32) -> bool {
    matches!(entry_type, TYPE_REFS | TYPE_INV)
}

fn is_cas_seed_key(key: &str) -> bool {
    parse_key(key)
        .map(|parts| {
            matches!(
                parts.resource_type,
                TYPE_CASP | TYPE_FACE | TYPE_SKINTONE
            )
        })
        .unwrap_or(false)
}

fn collect_household_object_keys(package: &DBPF<'_>) -> HashSet<String> {
    let mut keys = HashSet::new();
    let mut objn_instances = Vec::new();
    for entry in &package.files {
        if let Some(container_keys) = save_container_entry_keys(entry) {
            // CAS keys come from the household's SIMO outfits; reference
            // stores would only duplicate them or resurrect stale parts.
            keys.extend(
                container_keys
                    .into_iter()
                    .filter(|key| !is_cas_seed_key(key)),
            );
        } else if entry.resource_type == TYPE_OBJN {
            objn_instances.extend(collect_objn_catalog_instances(entry.data()));
        } else {
            keys.extend(collect_type_first_reference_keys(entry.data(), TYPE_OBJD));
            keys.extend(
                collect_type_first_reference_keys(entry.data(), TYPE_OBJK)
                    .iter()
                    .filter_map(|key| parse_key(key).ok())
                    .filter_map(normalize_save_reference_parts),
            );
        }
    }
    let covered = objd_instances_in_keys(&keys);
    keys.extend(uncovered_objn_catalog_keys(&objn_instances, &covered));
    keys
}

fn collect_sime_save_references(
    data: &[u8],
    simo_refs: &mut HashSet<(u32, u64)>,
    direct_keys: &mut HashSet<String>,
) {
    for window in data.windows(16) {
        let resource_type = u32::from_le_bytes(window[12..16].try_into().unwrap());
        if !matches!(resource_type, TYPE_SIMO | TYPE_SKINTONE) {
            continue;
        }
        let parts = ResourceKeyParts {
            resource_type,
            resource_group: u32::from_le_bytes(window[8..12].try_into().unwrap()),
            instance: u64::from_le_bytes(window[0..8].try_into().unwrap()),
        };
        if is_null_resource_key(parts) || parts.instance == 0 {
            continue;
        }
        if resource_type == TYPE_SIMO {
            simo_refs.insert((parts.resource_group, parts.instance));
        } else {
            direct_keys.insert(key_string_from_parts(parts));
        }
    }
}

fn add_usage_reference(usage: &mut Vec<UsageReference>, key: String, context: UsageContext) {
    if usage.iter().any(|r| r.key == key && r.context == context) {
        return;
    }
    usage.push(UsageReference { key, context });
}

fn collect_sime_usage_references(
    data: &[u8],
    context: &UsageContext,
    simo_refs: &mut HashMap<(u32, u64), Vec<UsageContext>>,
    usage: &mut Vec<UsageReference>,
) {
    for window in data.windows(16) {
        let resource_type = u32::from_le_bytes(window[12..16].try_into().unwrap());
        if !matches!(resource_type, TYPE_SIMO | TYPE_SKINTONE) {
            continue;
        }
        let parts = ResourceKeyParts {
            resource_type,
            resource_group: u32::from_le_bytes(window[8..12].try_into().unwrap()),
            instance: u64::from_le_bytes(window[0..8].try_into().unwrap()),
        };
        if is_null_resource_key(parts) || parts.instance == 0 {
            continue;
        }
        if resource_type == TYPE_SIMO {
            simo_refs
                .entry((parts.resource_group, parts.instance))
                .or_default()
                .push(context.clone());
        } else {
            add_usage_reference(usage, key_string_from_parts(parts), context.clone());
        }
    }
}

fn filter_usage_to_keys(data: &mut InputUsageData, allowed_keys: &HashSet<String>) {
    data.all_keys.retain(|key| allowed_keys.contains(key));
    data.usage
        .retain(|reference| allowed_keys.contains(&reference.key));
}

fn usage_by_key(references: &[UsageReference]) -> HashMap<String, Vec<UsageContext>> {
    let mut by_key: HashMap<String, Vec<UsageContext>> = HashMap::new();
    for reference in references {
        let contexts = by_key.entry(reference.key.clone()).or_default();
        if !contexts.iter().any(|context| context == &reference.context) {
            contexts.push(reference.context.clone());
        }
    }
    by_key
}

fn save_game_child_files(path: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = std::fs::read_dir(path)
        .map_err(|e| format!("Could not read save game folder {}: {e}", path.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    files.sort();
    Ok(files)
}

fn famd_member_sim_ids(data: &[u8], known_sim_ids: &HashSet<u64>) -> Vec<u64> {
    const NAME_LENGTH_OFFSET: usize = 16;
    const NAME_OFFSET: usize = 20;

    let Some(count_bytes) = data.get(NAME_LENGTH_OFFSET..NAME_OFFSET) else {
        return Vec::new();
    };
    let count = u32::from_le_bytes(count_bytes.try_into().unwrap()) as usize;
    let Some(scan_start) = NAME_OFFSET.checked_add(count.saturating_mul(2)) else {
        return Vec::new();
    };
    if scan_start >= data.len() {
        return Vec::new();
    }

    let mut found = HashSet::new();
    for window in data[scan_start..].windows(8) {
        let sim_id = u64::from_le_bytes(window.try_into().unwrap());
        if sim_id != 0 && known_sim_ids.contains(&sim_id) {
            found.insert(sim_id);
        }
    }

    let mut found = found.into_iter().collect::<Vec<_>>();
    found.sort_unstable();
    found
}

fn save_households_by_id(files: &[PathBuf]) -> HashMap<u64, String> {
    let mut households = HashMap::new();
    let mut ambiguous = HashSet::new();

    for nhd in files
        .iter()
        .filter(|file| matches!(path_extension_lower(file).as_deref(), Some("nhd")))
    {
        let Ok(bytes) = read_dbpf_bytes(&nhd.to_string_lossy()) else {
            continue;
        };
        let Ok(package) = DBPF::new(&bytes) else {
            continue;
        };

        for entry in package
            .files
            .iter()
            .filter(|entry| entry.resource_type == TYPE_FAMD)
        {
            if entry.instance == 0 {
                continue;
            }
            let Some(name) = family_name_from_famd(entry.data()) else {
                continue;
            };
            match households.get(&entry.instance) {
                Some(existing) if existing != &name => {
                    ambiguous.insert(entry.instance);
                }
                None => {
                    households.insert(entry.instance, name);
                }
                _ => {}
            }
        }
    }

    households.retain(|id, _| !ambiguous.contains(id));
    households
}

fn inferred_save_households(
    files: &[PathBuf],
    known_sim_ids: &HashSet<u64>,
) -> HashMap<u64, (u64, String)> {
    let mut candidates: HashMap<u64, Vec<(u64, String)>> = HashMap::new();

    for nhd in files
        .iter()
        .filter(|file| matches!(path_extension_lower(file).as_deref(), Some("nhd")))
    {
        let Ok(bytes) = read_dbpf_bytes(&nhd.to_string_lossy()) else {
            continue;
        };
        let Ok(package) = DBPF::new(&bytes) else {
            continue;
        };

        for entry in package
            .files
            .iter()
            .filter(|entry| entry.resource_type == TYPE_FAMD)
        {
            let Some(household_name) = family_name_from_famd(entry.data()) else {
                continue;
            };
            let household_id = if entry.instance != 0 {
                entry.instance
            } else {
                stable_name_id(&household_name)
            };

            for sim_id in famd_member_sim_ids(entry.data(), known_sim_ids) {
                candidates
                    .entry(sim_id)
                    .or_default()
                    .push((household_id, household_name.clone()));
            }
        }
    }

    // Only accept unambiguous memberships. A guessed association is worse than
    // leaving the object at world level.
    candidates
        .into_iter()
        .filter_map(|(sim_id, households)| {
            let mut unique = households;
            unique.sort();
            unique.dedup();
            (unique.len() == 1).then(|| (sim_id, unique.remove(0)))
        })
        .collect()
}

fn with_inferred_household(
    context: &UsageContext,
    households: &HashMap<u64, (u64, String)>,
) -> UsageContext {
    match context {
        UsageContext::Sim {
            sim_id,
            sim_name,
            is_npc,
            ..
        } => {
            let Some((household_id, household_name)) = households.get(sim_id) else {
                return context.clone();
            };
            UsageContext::Sim {
                sim_id: *sim_id,
                sim_name: sim_name.clone(),
                household_id: Some(*household_id),
                household_name: Some(household_name.clone()),
                is_npc: *is_npc,
            }
        }
        _ => context.clone(),
    }
}

#[derive(Default)]
struct SaveScanStats {
    travel_db: bool,
    export_dbs: usize,
    nhds: usize,
    simes: usize,
    simos_readable: usize,
    simos_failed: usize,
    simos_referenced: usize,
    fallback_keys: usize,
    world_container_keys: usize,
    keys_before_official: usize,
    official_removed: usize,
}

impl SaveScanStats {
    fn from_files(files: &[PathBuf]) -> Self {
        let mut stats = SaveScanStats::default();
        for file in files {
            let name = file
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if name == "traveldb.package" {
                stats.travel_db = true;
            } else if name.ends_with("exportdb.package") {
                stats.export_dbs += 1;
            }
            if matches!(path_extension_lower(file).as_deref(), Some("nhd")) {
                stats.nhds += 1;
            }
        }
        stats
    }

    fn describe(&self) -> String {
        format!(
            "Scan details: TravelDB {}, {} ExportDB, {} world database(s), {} Sim record(s), {} readable outfit(s), {} unreadable outfit(s), {} outfit(s) referenced by TravelDB, {} key(s) in unreferenced outfits, {} key(s) in world reference/script containers, {} key(s) extracted, {} removed as official game resources.",
            if self.travel_db { "present" } else { "missing" },
            self.export_dbs,
            self.nhds,
            self.simes,
            self.simos_readable,
            self.simos_failed,
            self.simos_referenced,
            self.fallback_keys,
            self.world_container_keys,
            self.keys_before_official,
            self.official_removed,
        )
    }
}

/// Last-resort key collection for saves whose referenced Sims yield no CC:
/// outfits (SIMO) and Sim records (SIME) can also live outside the ExportDB
/// (TravelDB, world databases), especially in cleaned or partial saves, and
/// reference/script containers (REFS/OBJS/INV/OBJN) in any save file list
/// the CAS/object keys directly. `covered_objd_instances` are the objects
/// the main scan already found, so OBJN catalog IDs do not resurrect
/// official objects under a group-0 twin key.
fn collect_save_rescue_keys(
    files: &[PathBuf],
    covered_objd_instances: &HashSet<u64>,
) -> HashSet<String> {
    let mut keys = HashSet::new();
    let mut evidence_cas_keys = HashSet::new();
    let mut script_cas_keys = HashSet::new();
    for file in files {
        if !matches!(
            path_extension_lower(file).as_deref(),
            Some("package") | Some("nhd")
        ) {
            continue;
        }
        let Ok(bytes) = read_dbpf_bytes(&file.to_string_lossy()) else {
            continue;
        };
        let Ok(package) = DBPF::new(&bytes) else {
            continue;
        };
        let mut objn_instances = Vec::new();
        for entry in &package.files {
            match entry.resource_type {
                TYPE_SIMO => {
                    if let Ok(simo_keys) = read_simo_resource_keys(entry.data()) {
                        keys.extend(simo_keys);
                    }
                }
                TYPE_SIME => {
                    let mut ignored_refs = HashSet::new();
                    collect_sime_save_references(entry.data(), &mut ignored_refs, &mut keys);
                }
                TYPE_OBJN => {
                    objn_instances.extend(collect_objn_catalog_instances(entry.data()));
                }
                _ => {
                    if let Some(container_keys) = save_container_entry_keys(entry) {
                        for key in container_keys {
                            if is_cas_seed_key(&key) {
                                if container_cas_is_evidence_of_use(entry.resource_type) {
                                    evidence_cas_keys.insert(key);
                                } else {
                                    script_cas_keys.insert(key);
                                }
                            } else {
                                keys.insert(key);
                            }
                        }
                    }
                }
            }
        }
        let mut covered = covered_objd_instances.clone();
        covered.extend(objd_instances_in_keys(&keys));
        keys.extend(uncovered_objn_catalog_keys(&objn_instances, &covered));
    }
    // Outfits are the truth when readable; otherwise world REFS/INV CAS
    // keys are the worn parts and OBJS script-state CAS keys are only a
    // last resort (see container_cas_is_evidence_of_use).
    if !keys.iter().any(|key| is_cas_seed_key(key)) {
        if evidence_cas_keys.is_empty() {
            keys.extend(script_cas_keys);
        } else {
            keys.extend(evidence_cas_keys);
        }
    }
    keys
}

impl SaveGameReader {
    fn supports(path: &Path) -> bool {
        if !path.is_dir() {
            return false;
        }
        let Ok(files) = save_game_child_files(path) else {
            return false;
        };
        let has_nhd = files
            .iter()
            .any(|file| matches!(path_extension_lower(file).as_deref(), Some("nhd")));
        let has_save_database = files.iter().any(|file| {
            let name = file
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            name == "traveldb.package" || name.ends_with("exportdb.package")
        });
        has_nhd && has_save_database
    }

    fn resource_keys(path: &Path) -> Result<HashSet<String>, String> {
        if !Self::supports(path) {
            return Err(
                "The selected folder is not a recognizable The Sims 3 save game.".to_string(),
            );
        }
        let files = save_game_child_files(path)?;
        let mut stats = SaveScanStats::from_files(&files);
        let mut keys = HashSet::new();
        let mut referenced_simos = HashSet::new();
        let mut readable_simo_count = 0usize;

        if let Some(travel_db) = files.iter().find(|file| {
            file.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.eq_ignore_ascii_case("TravelDB.package"))
                .unwrap_or(false)
        }) {
            let bytes = read_dbpf_bytes(&travel_db.to_string_lossy())?;
            let package =
                DBPF::new(&bytes).map_err(|e| format!("Invalid TravelDB.package: {e:?}"))?;
            for entry in package
                .files
                .iter()
                .filter(|entry| entry.resource_type == TYPE_SIME)
            {
                stats.simes += 1;
                collect_sime_save_references(entry.data(), &mut referenced_simos, &mut keys);
            }
        }

        let mut referenced_simo_keys = HashSet::new();
        let mut fallback_simo_keys = HashSet::new();
        let mut referenced_simo_count = 0usize;
        for export_db in files.iter().filter(|file| {
            file.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.to_ascii_lowercase().ends_with("exportdb.package"))
                .unwrap_or(false)
        }) {
            let bytes = read_dbpf_bytes(&export_db.to_string_lossy())?;
            let package = DBPF::new(&bytes)
                .map_err(|e| format!("Invalid ExportDB package {}: {e:?}", export_db.display()))?;
            for entry in package
                .files
                .iter()
                .filter(|entry| entry.resource_type == TYPE_SIMO)
            {
                let Ok(simo_keys) = read_simo_resource_keys(entry.data()) else {
                    stats.simos_failed += 1;
                    continue;
                };
                readable_simo_count += 1;
                fallback_simo_keys.extend(simo_keys.iter().cloned());
                if referenced_simos.contains(&(entry.resource_group, entry.instance)) {
                    referenced_simo_count += 1;
                    referenced_simo_keys.extend(simo_keys);
                }
            }
        }
        if referenced_simo_count > 0 {
            keys.extend(referenced_simo_keys);
        } else {
            keys.extend(fallback_simo_keys.iter().cloned());
        }

        let mut world_container_keys = HashSet::new();
        let mut evidence_cas_container_keys = HashSet::new();
        let mut script_cas_container_keys = HashSet::new();
        let mut objn_instances = Vec::new();
        for nhd in files
            .iter()
            .filter(|file| matches!(path_extension_lower(file).as_deref(), Some("nhd")))
        {
            let bytes = read_dbpf_bytes(&nhd.to_string_lossy())?;
            let package = DBPF::new(&bytes)
                .map_err(|e| format!("Invalid NHD world database {}: {e:?}", nhd.display()))?;
            for entry in &package.files {
                if let Some(container_keys) = save_container_entry_keys(entry) {
                    // A normal save's reference stores list the CAS keys of
                    // every Sim in town; those are already collected via
                    // the outfits, so container CAS keys are only used
                    // when no outfit could be read at all (e.g. a CAS save
                    // with no ExportDB/Sim records). Then the world REFS
                    // store names the worn parts (verified against the
                    // same Sims in the Library); OBJS script-state CAS
                    // keys are resources script objects reference, not
                    // worn parts, and only seed as a last resort.
                    for key in container_keys {
                        if is_cas_seed_key(&key) {
                            if container_cas_is_evidence_of_use(entry.resource_type) {
                                evidence_cas_container_keys.insert(key);
                            } else {
                                script_cas_container_keys.insert(key);
                            }
                        } else {
                            world_container_keys.insert(key.clone());
                            keys.insert(key);
                        }
                    }
                } else if entry.resource_type == TYPE_OBJN {
                    objn_instances.extend(collect_objn_catalog_instances(entry.data()));
                } else if is_save_seed_type(entry.resource_type) {
                    let key = key_string(entry);
                    if !is_null_key_string(&key) {
                        keys.insert(key);
                    }
                }
            }
        }
        if referenced_simo_count == 0 && !keys.iter().any(|key| is_cas_seed_key(key)) {
            let cas_container_keys = if evidence_cas_container_keys.is_empty() {
                script_cas_container_keys
            } else {
                evidence_cas_container_keys
            };
            world_container_keys.extend(cas_container_keys.iter().cloned());
            keys.extend(cas_container_keys);
        }
        let covered_objd_instances = objd_instances_in_keys(&keys);
        let objn_keys = uncovered_objn_catalog_keys(&objn_instances, &covered_objd_instances);
        world_container_keys.extend(objn_keys.iter().cloned());
        keys.extend(objn_keys);

        stats.simos_readable = readable_simo_count;
        stats.simos_referenced = referenced_simo_count;
        stats.fallback_keys = fallback_simo_keys.len();
        stats.world_container_keys = world_container_keys.len();
        stats.keys_before_official = keys.len();
        stats.official_removed = remove_official_game_keys(&mut keys)?;
        if keys.is_empty() {
            // The TravelDB may reference only a subset of the town (or the
            // ExportDB may be missing): rescue keys from unreferenced
            // outfits and from SIMO/SIME records in the other save files
            // instead of reporting a save with CC as having none.
            let mut rescued = fallback_simo_keys.clone();
            rescued.extend(collect_save_rescue_keys(&files, &covered_objd_instances));
            remove_official_game_keys(&mut rescued)?;
            keys = rescued;
        }
        if keys.is_empty() {
            if readable_simo_count == 0 {
                return Err(format!(
                    "The save game contains no readable Sim or object references. {}",
                    stats.describe()
                ));
            }
            return Err(format!(
                "The save game does not contain referenced custom-content keys. {}",
                stats.describe()
            ));
        }
        Ok(keys)
    }

    fn usage_data(path: &Path) -> Result<InputUsageData, String> {
        if !Self::supports(path) {
            return Err(
                "The selected folder is not a recognizable The Sims 3 save game.".to_string(),
            );
        }
        let files = save_game_child_files(path)?;
        let mut stats = SaveScanStats::from_files(&files);
        let mut all_keys = HashSet::new();
        let mut usage = Vec::new();
        let mut referenced_simos: HashMap<(u32, u64), Vec<UsageContext>> = HashMap::new();
        let mut readable_simo_count = 0usize;
        let mut known_sim_ids = HashSet::new();

        if let Some(travel_db) = files.iter().find(|file| {
            file.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.eq_ignore_ascii_case("TravelDB.package"))
                .unwrap_or(false)
        }) {
            let bytes = read_dbpf_bytes(&travel_db.to_string_lossy())?;
            let package =
                DBPF::new(&bytes).map_err(|e| format!("Invalid TravelDB.package: {e:?}"))?;
            for entry in package
                .files
                .iter()
                .filter(|entry| entry.resource_type == TYPE_SIME)
            {
                stats.simes += 1;
                let sim_id = entry.instance;
                known_sim_ids.insert(sim_id);
                let context = UsageContext::Sim {
                    sim_id,
                    sim_name: crate::library::sime_export_name(entry.data())
                        .unwrap_or_else(|| fallback_sim_name(sim_id)),
                    household_id: None,
                    household_name: None,
                    is_npc: false,
                };
                collect_sime_usage_references(
                    entry.data(),
                    &context,
                    &mut referenced_simos,
                    &mut usage,
                );
            }
        }

        let households_by_id = save_households_by_id(&files);
        let inferred_households = inferred_save_households(&files, &known_sim_ids);
        if !inferred_households.is_empty() {
            for contexts in referenced_simos.values_mut() {
                for context in contexts.iter_mut() {
                    *context = with_inferred_household(context, &inferred_households);
                }
            }
            for reference in usage.iter_mut() {
                reference.context =
                    with_inferred_household(&reference.context, &inferred_households);
            }
        }

        let mut fallback_simo_keys = HashSet::new();
        let mut referenced_simo_count = 0usize;
        for export_db in files.iter().filter(|file| {
            file.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.to_ascii_lowercase().ends_with("exportdb.package"))
                .unwrap_or(false)
        }) {
            let bytes = read_dbpf_bytes(&export_db.to_string_lossy())?;
            let package = DBPF::new(&bytes)
                .map_err(|e| format!("Invalid ExportDB package {}: {e:?}", export_db.display()))?;
            for entry in package
                .files
                .iter()
                .filter(|entry| entry.resource_type == TYPE_SIMO)
            {
                let Ok(simo_keys) = read_simo_resource_keys(entry.data()) else {
                    stats.simos_failed += 1;
                    continue;
                };
                readable_simo_count += 1;
                fallback_simo_keys.extend(simo_keys.iter().cloned());
                if let Some(contexts) =
                    referenced_simos.get(&(entry.resource_group, entry.instance))
                {
                    referenced_simo_count += 1;
                    for key in simo_keys {
                        all_keys.insert(key.clone());
                        for context in contexts {
                            add_usage_reference(&mut usage, key.clone(), context.clone());
                        }
                    }
                }
            }
        }
        if referenced_simo_count == 0 {
            for key in fallback_simo_keys.iter().cloned() {
                all_keys.insert(key.clone());
                add_usage_reference(&mut usage, key, UsageContext::Unresolved);
            }
        } else {
            for reference in &usage {
                all_keys.insert(reference.key.clone());
            }
        }

        // Keys already attributed to a Sim/household keep that context:
        // the world reference store also lists them, and adding a World
        // usage on top would regroup a Sim's CC as shared/world CC.
        let pre_world_keys = all_keys.clone();
        let mut world_container_keys = HashSet::new();
        let mut evidence_cas_container_keys: Vec<(String, UsageContext)> = Vec::new();
        let mut script_cas_container_keys: Vec<(String, UsageContext)> = Vec::new();
        let mut attributed_container_keys = HashSet::new();
        let mut objn_catalog: Vec<(u64, UsageContext)> = Vec::new();
        for nhd in files
            .iter()
            .filter(|file| matches!(path_extension_lower(file).as_deref(), Some("nhd")))
        {
            let world_name = world_name_from_nhd(nhd);
            let context = UsageContext::World {
                world_id: None,
                world_name,
            };
            let bytes = read_dbpf_bytes(&nhd.to_string_lossy())?;
            let package = DBPF::new(&bytes)
                .map_err(|e| format!("Invalid NHD world database {}: {e:?}", nhd.display()))?;
            for entry in &package.files {
                let (object_keys, object_context) =
                    if let Some(container_keys) = save_container_entry_keys(entry) {
                        // See resource_keys: container CAS keys are only
                        // used when no referenced outfit could be read.
                        let entry_type = entry.resource_type;
                        let container_keys = container_keys
                            .into_iter()
                            .filter(|key| {
                                if is_cas_seed_key(key) {
                                    if container_cas_is_evidence_of_use(entry_type) {
                                        evidence_cas_container_keys
                                            .push((key.clone(), context.clone()));
                                    } else {
                                        script_cas_container_keys
                                            .push((key.clone(), context.clone()));
                                    }
                                    false
                                } else {
                                    true
                                }
                            })
                            .collect::<HashSet<_>>();
                        world_container_keys.extend(container_keys.iter().cloned());
                        let object_context = if entry.resource_type == TYPE_INV {
                            households_by_id
                                .get(&entry.instance)
                                .map(|household_name| UsageContext::HouseholdObjects {
                                    household_id: entry.instance,
                                    household_name: household_name.clone(),
                                    lot_id: None,
                                    lot_name: None,
                                })
                                .or_else(|| {
                                    inferred_households.get(&entry.instance).map(
                                        |(household_id, household_name)| {
                                            UsageContext::HouseholdObjects {
                                                household_id: *household_id,
                                                household_name: household_name.clone(),
                                                lot_id: None,
                                                lot_name: None,
                                            }
                                        },
                                    )
                                })
                                .unwrap_or_else(|| context.clone())
                        } else {
                            context.clone()
                        };
                        (container_keys, object_context)
                    } else if entry.resource_type == TYPE_OBJN {
                        objn_catalog.extend(
                            collect_objn_catalog_instances(entry.data())
                                .into_iter()
                                .map(|instance| (instance, context.clone())),
                        );
                        (HashSet::new(), context.clone())
                    } else if is_save_seed_type(entry.resource_type) {
                        let key = key_string(entry);
                        let keys = if is_null_key_string(&key) {
                            HashSet::new()
                        } else {
                            HashSet::from([key])
                        };
                        (keys, context.clone())
                    } else {
                        (HashSet::new(), context.clone())
                    };
                for key in object_keys {
                    all_keys.insert(key.clone());
                    if !pre_world_keys.contains(&key)
                        && attributed_container_keys.insert(key.clone())
                    {
                        add_usage_reference(&mut usage, key, object_context.clone());
                    }
                }
            }
        }
        if referenced_simo_count == 0 && !all_keys.iter().any(|key| is_cas_seed_key(key)) {
            // Same rule as resource_keys: world REFS/INV CAS keys are the
            // worn parts when no outfit could be read; OBJS script-state
            // CAS keys only seed as a last resort.
            let cas_container_keys = if evidence_cas_container_keys.is_empty() {
                script_cas_container_keys
            } else {
                evidence_cas_container_keys
            };
            for (key, object_context) in cas_container_keys {
                world_container_keys.insert(key.clone());
                all_keys.insert(key.clone());
                if !pre_world_keys.contains(&key)
                    && attributed_container_keys.insert(key.clone())
                {
                    add_usage_reference(&mut usage, key, object_context);
                }
            }
        }
        let covered_objd_instances = objd_instances_in_keys(&all_keys);
        for (instance, object_context) in objn_catalog {
            if covered_objd_instances.contains(&instance) {
                continue;
            }
            let key = key_string_from_parts(ResourceKeyParts {
                resource_type: TYPE_OBJD,
                resource_group: 0,
                instance,
            });
            world_container_keys.insert(key.clone());
            all_keys.insert(key.clone());
            if !pre_world_keys.contains(&key) && attributed_container_keys.insert(key.clone()) {
                add_usage_reference(&mut usage, key, object_context);
            }
        }

        stats.simos_readable = readable_simo_count;
        stats.simos_referenced = referenced_simo_count;
        stats.fallback_keys = fallback_simo_keys.len();
        stats.world_container_keys = world_container_keys.len();
        stats.keys_before_official = all_keys.len();
        let mut filtered = all_keys.clone();
        stats.official_removed = remove_official_game_keys(&mut filtered)?;
        if filtered.is_empty() {
            // Same rescue as resource_keys: referenced Sims yielding no CC
            // must not hide CC sitting in unreferenced outfits or in
            // SIMO/SIME records outside the ExportDB.
            let mut rescued = fallback_simo_keys.clone();
            rescued.extend(collect_save_rescue_keys(&files, &covered_objd_instances));
            remove_official_game_keys(&mut rescued)?;
            for key in rescued {
                all_keys.insert(key.clone());
                add_usage_reference(&mut usage, key, UsageContext::Unresolved);
            }
            filtered = all_keys.clone();
            remove_official_game_keys(&mut filtered)?;
        }
        let mut data = InputUsageData { all_keys, usage };
        filter_usage_to_keys(&mut data, &filtered);
        if data.all_keys.is_empty() {
            if readable_simo_count == 0 {
                return Err(format!(
                    "The save game contains no readable Sim or object references. {}",
                    stats.describe()
                ));
            }
            return Err(format!(
                "The save game does not contain referenced custom-content keys. {}",
                stats.describe()
            ));
        }
        Ok(data)
    }
}

fn is_sims3_install_root(root: &Path) -> bool {
    root.join("GameData")
        .join("Shared")
        .join("Packages")
        .is_dir()
}

fn normalize_sims3_install_root(value: &str) -> Option<PathBuf> {
    let value = value.trim().trim_matches('"');
    if value.is_empty() {
        return None;
    }

    let path = PathBuf::from(value);

    // Accept either the install directory itself or a registry value that points
    // somewhere below it (for example <root>/Game/Bin/TS3W.exe).
    let mut candidate = Some(path.as_path());
    for _ in 0..=3 {
        let root = candidate?;
        if is_sims3_install_root(root) {
            return Some(root.to_path_buf());
        }
        candidate = root.parent();
    }

    None
}

#[cfg(target_os = "windows")]
fn registry_string_value(key: &str, value: &str, registry_view: Option<&str>) -> Option<String> {
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let mut command = Command::new("reg.exe");
    command.creation_flags(CREATE_NO_WINDOW);
    command.args(["query", key, "/v", value]);
    if let Some(view) = registry_view {
        command.arg(format!("/reg:{view}"));
    }

    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }

    let text = String::from_utf8_lossy(&output.stdout);
    text.lines().find_map(|line| {
        ["REG_EXPAND_SZ", "REG_SZ"].iter().find_map(|kind| {
            let marker = line.find(kind)? + kind.len();
            let value = line[marker..].trim();
            (!value.is_empty()).then(|| value.to_string())
        })
    })
}

#[cfg(target_os = "windows")]
fn windows_registry_sims3_install_root() -> Option<PathBuf> {
    const REGISTRY_KEYS: [&str; 8] = [
        r"HKLM\SOFTWARE\Sims\The Sims 3",
        r"HKCU\SOFTWARE\Sims\The Sims 3",
        r"HKLM\SOFTWARE\Electronic Arts\Sims\The Sims 3",
        r"HKCU\SOFTWARE\Electronic Arts\Sims\The Sims 3",
        r"HKLM\SOFTWARE\Sims(Steam)\The Sims 3",
        r"HKCU\SOFTWARE\Sims(Steam)\The Sims 3",
        r"HKLM\SOFTWARE\Electronic Arts\Sims(Steam)\The Sims 3",
        r"HKCU\SOFTWARE\Electronic Arts\Sims(Steam)\The Sims 3",
    ];
    const REGISTRY_VIEWS: [Option<&str>; 3] = [Some("32"), Some("64"), None];
    const REGISTRY_VALUES: [&str; 3] = ["Install Dir", "InstallDir", "ExePath"];

    REGISTRY_KEYS.iter().find_map(|key| {
        REGISTRY_VIEWS.iter().find_map(|view| {
            REGISTRY_VALUES.iter().find_map(|value| {
                let raw = registry_string_value(key, value, *view)?;
                normalize_sims3_install_root(&raw)
            })
        })
    })
}

#[cfg(target_os = "windows")]
fn windows_common_sims3_install_root() -> Option<PathBuf> {
    const RELATIVE_INSTALL_DIRS: [&str; 4] = [
        "EA Games/The Sims 3",
        "Origin Games/The Sims 3",
        "Electronic Arts/The Sims 3",
        "Steam/steamapps/common/The Sims 3",
    ];

    ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|variable| std::env::var_os(variable).map(PathBuf::from))
        .find_map(|program_files| {
            RELATIVE_INSTALL_DIRS.iter().find_map(|relative| {
                let root = program_files.join(relative);
                is_sims3_install_root(&root).then_some(root)
            })
        })
}

fn detect_sims3_install_root_uncached() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("VEIGA_TEST_GAME_ROOT") {
        if let Some(root) = normalize_sims3_install_root(&path) {
            return Some(root);
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(root) = windows_registry_sims3_install_root() {
            return Some(root);
        }
        if let Some(root) = windows_common_sims3_install_root() {
            return Some(root);
        }
    }

    None
}

fn detected_sims3_install_root() -> Option<PathBuf> {
    #[cfg(test)]
    {
        return detect_sims3_install_root_uncached();
    }

    #[cfg(not(test))]
    {
        DETECTED_SIMS3_INSTALL_ROOT
            .get_or_init(detect_sims3_install_root_uncached)
            .clone()
    }
}

fn official_game_package_dirs(root: &Path) -> Vec<PathBuf> {
    let mut components = vec![root.to_path_buf()];
    if let Ok(entries) = std::fs::read_dir(root) {
        components.extend(entries.filter_map(|entry| {
            let entry = entry.ok()?;
            if !entry.file_type().ok()?.is_dir() {
                return None;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_uppercase();
            let is_pack = (name.starts_with("EP") || name.starts_with("SP"))
                && name[2..]
                    .chars()
                    .all(|character| character.is_ascii_digit());
            is_pack.then(|| entry.path())
        }));
    }

    components
        .into_iter()
        .map(|component| component.join("GameData").join("Shared").join("Packages"))
        .filter(|path| path.is_dir())
        .collect()
}

fn collect_official_game_resource_keys(root: &Path) -> HashSet<String> {
    let mut keys = HashSet::new();
    for package_dir in official_game_package_dirs(root) {
        let Ok(entries) = std::fs::read_dir(package_dir) else {
            continue;
        };
        for path in entries.filter_map(|entry| entry.ok().map(|entry| entry.path())) {
            if !path.is_file() || !matches!(path_extension_lower(&path).as_deref(), Some("package"))
            {
                continue;
            }
            let Ok(file) = File::open(&path) else {
                continue;
            };
            let Ok(mmap) = (unsafe { Mmap::map(&file) }) else {
                continue;
            };
            let Ok(package) = DBPF::new(&mmap) else {
                continue;
            };
            keys.extend(
                package
                    .files
                    .iter()
                    .filter(|entry| {
                        is_save_seed_type(entry.resource_type)
                            || entry.resource_type == TYPE_OBJK
                    })
                    .map(key_string)
                    .filter(|key| !is_null_key_string(key)),
            );
        }
    }
    keys
}

fn remove_keys_present_in_official_set(
    keys: &mut HashSet<String>,
    official_keys: &HashSet<String>,
) -> usize {
    let before = keys.len();
    keys.retain(|key| {
        if official_keys.contains(key) {
            return false;
        }
        // An official object referenced by its OBJK catalog key is
        // normalized to the OBJD seed during collection; remove it via
        // its OBJK counterpart even if no official OBJD entry was indexed.
        let Ok(parts) = parse_key(key) else {
            return true;
        };
        let counterpart_type = match parts.resource_type {
            TYPE_OBJD => TYPE_OBJK,
            TYPE_OBJK => TYPE_OBJD,
            _ => return true,
        };
        !official_keys.contains(&key_string_from_parts(ResourceKeyParts {
            resource_type: counterpart_type,
            ..parts
        }))
    });
    before - keys.len()
}

fn remove_official_game_keys(keys: &mut HashSet<String>) -> Result<usize, String> {
    #[cfg(test)]
    let Some(root) = std::env::var("VEIGA_TEST_GAME_ROOT")
        .ok()
        .map(PathBuf::from)
        .filter(|root| root.is_dir())
    else {
        return Ok(0);
    };
    #[cfg(not(test))]
    let Some(root) = detected_sims3_install_root() else {
        // The official-game comparison is a false-positive filter, not a prerequisite for
        // reading the input. If the game is installed in an unusual/custom location, keep
        // verification usable and simply skip this optional filter.
        return Ok(0);
    };

    #[cfg(test)]
    let official_keys_storage = collect_official_game_resource_keys(&root);
    #[cfg(test)]
    let official_keys = &official_keys_storage;
    #[cfg(not(test))]
    let official_keys = &OFFICIAL_GAME_RESOURCE_KEYS
        .get_or_init(|| {
            let keys = collect_official_game_resource_keys(&root);
            (root.clone(), keys)
        })
        .1;

    if official_keys.is_empty() {
        // Treat this index as optional for the same reason as install detection above.
        // A readable input should never fail verification only because the local game
        // files cannot be indexed for replacement filtering.
        return Ok(0);
    }

    Ok(remove_keys_present_in_official_set(keys, official_keys))
}

impl HouseholdReader {
    fn supports(package: &DBPF<'_>) -> bool {
        package
            .files
            .iter()
            .any(|entry| entry.resource_type == TYPE_SIMO)
    }

    fn supports_sims3pack(package: &DBPF<'_>) -> bool {
        Self::supports(package)
            && package
                .files
                .iter()
                .all(|entry| entry.resource_type != TYPE_SIME)
    }

    fn resource_keys(package: &DBPF<'_>) -> Result<HashSet<String>, String> {
        let mut keys = package
            .files
            .iter()
            .filter(|entry| is_save_seed_type(entry.resource_type))
            .map(key_string)
            .filter(|key| !is_null_key_string(key))
            .collect::<HashSet<_>>();
        let mut valid_simo_resources = 0usize;
        let mut first_error = None;
        for entry in package
            .files
            .iter()
            .filter(|entry| entry.resource_type == TYPE_SIMO)
        {
            match read_simo_resource_keys(entry.data()) {
                Ok(simo_keys) => {
                    valid_simo_resources += 1;
                    keys.extend(simo_keys);
                }
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        if valid_simo_resources == 0 {
            return Err(first_error.unwrap_or_else(|| {
                "The household package has no readable SIMO resources.".to_string()
            }));
        }
        keys.extend(collect_household_object_keys(package));
        remove_official_game_keys(&mut keys)?;
        if keys.is_empty() {
            return Err("The household package does not contain referenced CC keys.".to_string());
        }
        Ok(keys)
    }

    fn usage_data(package: &DBPF<'_>, input_path: &Path) -> Result<InputUsageData, String> {
        let household_name = package
            .files
            .iter()
            .find(|entry| entry.resource_type == TYPE_FAMD)
            .and_then(|entry| family_name_from_famd(entry.data()))
            .unwrap_or_else(|| {
                input_path
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .filter(|stem| !stem.trim().is_empty())
                    .map(|stem| sanitize_file_name(&stem))
                    .unwrap_or_else(|| "Household".to_string())
            });
        let household_id = stable_name_id(&household_name);
        let mut all_keys = HashSet::new();
        let mut usage = Vec::new();
        let mut valid_simo_resources = 0usize;
        let mut first_error = None;
        for entry in package
            .files
            .iter()
            .filter(|entry| entry.resource_type == TYPE_SIMO)
        {
            match read_simo_resource_keys(entry.data()) {
                Ok(simo_keys) => {
                    valid_simo_resources += 1;
                    let sim_id = entry.instance;
                    let context = UsageContext::Sim {
                        sim_id,
                        sim_name: fallback_sim_name(sim_id),
                        household_id: Some(household_id),
                        household_name: Some(household_name.clone()),
                        is_npc: false,
                    };
                    for key in simo_keys {
                        all_keys.insert(key.clone());
                        add_usage_reference(&mut usage, key, context.clone());
                    }
                }
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        if valid_simo_resources == 0 {
            return Err(first_error.unwrap_or_else(|| {
                "The household package has no readable SIMO resources.".to_string()
            }));
        }
        let context = UsageContext::HouseholdObjects {
            household_id,
            household_name,
            lot_id: None,
            lot_name: None,
        };
        for key in collect_household_object_keys(package) {
            all_keys.insert(key.clone());
            add_usage_reference(&mut usage, key, context.clone());
        }
        let mut filtered = all_keys.clone();
        remove_official_game_keys(&mut filtered)?;
        let mut data = InputUsageData { all_keys, usage };
        filter_usage_to_keys(&mut data, &filtered);
        if data.all_keys.is_empty() {
            return Err("The household package does not contain referenced CC keys.".to_string());
        }
        Ok(data)
    }
}

fn family_name_from_famd(data: &[u8]) -> Option<String> {
    const NAME_LENGTH_OFFSET: usize = 16;
    const NAME_OFFSET: usize = 20;
    const MAX_NAME_UNITS: usize = 128;

    let count =
        u32::from_le_bytes(data.get(NAME_LENGTH_OFFSET..NAME_OFFSET)?.try_into().ok()?) as usize;
    if count == 0 || count > MAX_NAME_UNITS {
        return None;
    }

    let byte_count = count.checked_mul(2)?;
    let raw_name = data.get(NAME_OFFSET..NAME_OFFSET.checked_add(byte_count)?)?;
    let words = raw_name
        .chunks_exact(2)
        .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
        .collect::<Vec<_>>();
    let decoded = String::from_utf16(&words).ok()?;
    let trimmed = decoded.trim();
    let family_name = trimmed
        .strip_prefix("NRaas.Porter:")
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(trimmed);
    if family_name.is_empty() {
        return None;
    }

    let sanitized = sanitize_file_name(family_name);
    (sanitized != "resource").then_some(sanitized)
}

fn household_package_output_name(input_path: &Path) -> Option<String> {
    if !matches!(path_extension_lower(input_path).as_deref(), Some("package")) {
        return None;
    }

    let bytes = read_dbpf_bytes(input_path.to_str()?).ok()?;
    let package = DBPF::new(&bytes).ok()?;
    if !HouseholdReader::supports(&package)
        || package
            .files
            .iter()
            .any(|entry| entry.resource_type == TYPE_SIME)
    {
        return None;
    }

    package
        .files
        .iter()
        .find(|entry| entry.resource_type == TYPE_FAMD)
        .and_then(|entry| family_name_from_famd(entry.data()))
}

fn input_match_keys(input_file: &str) -> Result<HashSet<String>, String> {
    let input_path = Path::new(input_file);
    if SaveGameReader::supports(input_path) {
        return SaveGameReader::resource_keys(input_path);
    }
    if input_path.is_dir() {
        return Err("The selected folder is not a recognizable The Sims 3 save game.".to_string());
    }
    if matches!(path_extension_lower(input_path).as_deref(), Some("sim")) {
        return SimReader::resource_keys(input_path);
    }

    let resolved = resolve_input(input_file).map_err(|e| e.to_string())?;
    let package_path = resolved.merged_package.to_string_lossy().to_string();
    let package_bytes = read_dbpf_bytes(&package_path)?;
    let package =
        DBPF::new(&package_bytes).map_err(|e| format!("Invalid DBPF container: {e:?}"))?;
    let input_extension = path_extension_lower(input_path);
    let is_library_household = matches!(input_extension.as_deref(), Some("package"))
        && HouseholdReader::supports(&package);
    let is_sims3pack_household = matches!(input_extension.as_deref(), Some("sims3pack"))
        && HouseholdReader::supports_sims3pack(&package);
    if is_library_household || is_sims3pack_household {
        return HouseholdReader::resource_keys(&package);
    }
    let mut keys: HashSet<String> = package
        .files
        .iter()
        .filter(|entry| {
            matches!(
                entry.resource_type,
                TYPE_CASP | TYPE_FACE | TYPE_SKINTONE | TYPE_OBJD | TYPE_XML
            )
        })
        .map(key_string)
        .collect();
    if keys.is_empty() {
        keys.extend(
            package
                .files
                .iter()
                .filter(|entry| entry.resource_type == TYPE_XML)
                .map(key_string),
        );
    }
    Ok(keys)
}

fn input_usage_data(input_file: &str) -> Result<InputUsageData, String> {
    let input_path = Path::new(input_file);
    if SaveGameReader::supports(input_path) {
        return SaveGameReader::usage_data(input_path);
    }
    if input_path.is_dir() {
        return Err("The selected folder is not a recognizable The Sims 3 save game.".to_string());
    }
    if matches!(path_extension_lower(input_path).as_deref(), Some("sim")) {
        return SimReader::usage_data(input_path);
    }
    let resolved = resolve_input(input_file).map_err(|e| e.to_string())?;
    let package_path = resolved.merged_package.to_string_lossy().to_string();
    let bytes = read_dbpf_bytes(&package_path)?;
    let package = DBPF::new(&bytes).map_err(|e| format!("Invalid DBPF container: {e:?}"))?;
    let ext = path_extension_lower(input_path);
    let library = matches!(ext.as_deref(), Some("package")) && HouseholdReader::supports(&package);
    let s3p = matches!(ext.as_deref(), Some("sims3pack"))
        && HouseholdReader::supports_sims3pack(&package);
    if library || s3p {
        return HouseholdReader::usage_data(&package, input_path);
    }
    let keys = input_match_keys(input_file)?;
    let usage = keys
        .iter()
        .cloned()
        .map(|key| UsageReference {
            key,
            context: UsageContext::Unresolved,
        })
        .collect();
    Ok(InputUsageData {
        all_keys: keys,
        usage,
    })
}

fn build_logical_items(package: &DBPF<'_>) -> Vec<ResourceItem> {
    let name_map = package_resource_names(package);
    let mut items = Vec::new();
    items.extend(build_casp_group_items(package, "", &name_map));
    items.extend(build_skintone_group_items(package, "", &name_map));
    items.extend(build_face_group_items(package, "", &name_map));
    items.extend(
        package
            .files
            .iter()
            .filter(|entry| {
                is_save_seed_type(entry.resource_type)
                    && !matches!(
                        entry.resource_type,
                        TYPE_CASP | TYPE_FACE | TYPE_SKINTONE
                    )
            })
            .map(|entry| build_item(package, entry, &name_map)),
    );

    let mut deduped = Vec::new();
    let mut seen = HashSet::new();
    for item in items {
        if seen.insert(item.key.clone()) {
            deduped.push(item);
        }
    }
    deduped.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
    deduped
}

fn fallback_items_from_matches(
    package: &DBPF<'_>,
    find_keys: &HashSet<String>,
) -> Vec<ResourceItem> {
    let name_map = package_resource_names(package);
    package
        .files
        .iter()
        .filter(|entry| {
            is_save_seed_type(entry.resource_type) || entry.resource_type == TYPE_XML
        })
        .filter(|entry| find_keys.contains(&key_string(entry)))
        .map(|entry| build_item(package, entry, &name_map))
        .collect()
}

fn matched_logical_items(package: &DBPF<'_>, find_keys: &HashSet<String>) -> Vec<ResourceItem> {
    let mut matched: Vec<ResourceItem> = build_logical_items(package)
        .into_iter()
        .filter(|item| {
            let mut keys = HashSet::new();
            keys.insert(item.key.clone());
            expand_compound_keys(&keys)
                .iter()
                .any(|key| find_keys.contains(key))
        })
        .collect();

    if matched.is_empty() {
        matched = fallback_items_from_matches(package, find_keys);
    }

    let mut deduped = Vec::new();
    let mut seen = HashSet::new();
    for item in matched {
        if seen.insert(item.key.clone()) {
            deduped.push(item);
        }
    }
    deduped
}

fn exact_matched_keys(package: &DBPF<'_>, find_keys: &HashSet<String>) -> Vec<String> {
    let mut keys = package
        .files
        .iter()
        .map(key_string)
        .filter(|key| !is_null_key_string(key))
        .filter(|key| find_keys.contains(key))
        .collect::<Vec<_>>();
    keys.sort_unstable();
    keys.dedup();
    keys
}

fn is_safe_logical_identifier(parts: ResourceKeyParts) -> bool {
    is_save_seed_type(parts.resource_type)
}

fn logical_identities_for_key(base_key: &str) -> Vec<String> {
    let mut identities = base_key
        .split("||")
        .filter_map(|key| parse_key(key).ok())
        .filter(|parts| !is_null_resource_key(*parts))
        .filter(|parts| is_safe_logical_identifier(*parts))
        .map(|parts| format!("logical:{}", key_string_from_parts(parts)))
        .collect::<Vec<_>>();
    identities.sort_unstable();
    identities.dedup();
    identities
}

fn logical_identity(base_key: &str) -> Option<String> {
    logical_identities_for_key(base_key).into_iter().next()
}

fn logical_identities_from_keys(keys: &[String]) -> Vec<String> {
    let mut identities = keys
        .iter()
        .flat_map(|key| logical_identities_for_key(key))
        .collect::<Vec<_>>();
    identities.sort_unstable();
    identities.dedup();
    identities
}

fn logical_content_fingerprint(package: &DBPF<'_>, base_keys: &[String]) -> Option<String> {
    let selected = base_keys.iter().cloned().collect::<HashSet<_>>();
    let expanded = expand_selection_for_export(package, &selected, false)
        .unwrap_or_else(|_| expand_compound_keys(&selected));
    let expanded = expand_compound_keys(&expanded);
    let manifest_type = ResourceType::XMLManifest.to_u32().unwrap();
    let mut entries = package
        .files
        .iter()
        .filter(|entry| entry.resource_type != TYPE_KEY)
        .filter(|entry| entry.resource_type != manifest_type)
        .filter(|entry| expanded.contains(&key_string(entry)))
        .collect::<Vec<_>>();
    entries.sort_by_key(|entry| (entry.resource_type, entry.resource_group, entry.instance));

    if entries.is_empty() {
        return None;
    }

    let mut hasher = Sha256::new();
    for entry in entries {
        hasher.update(entry.resource_type.to_le_bytes());
        hasher.update(entry.resource_group.to_le_bytes());
        hasher.update(entry.instance.to_le_bytes());
        let data = entry.data();
        hasher.update((data.len() as u64).to_le_bytes());
        hasher.update(data);
    }
    Some(format!("{:x}", hasher.finalize()))
}

fn item_display_name(package: &DBPF<'_>, item: &ResourceItem) -> String {
    let stem = selection_output_stem(package, &item.key);
    if !stem.trim().is_empty() && stem != "resource" {
        stem
    } else {
        item.label.clone()
    }
}

fn result_display_name(path: &Path) -> String {
    path.file_stem()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

fn source_result_display_name(
    source_type: &str,
    source_path: &Path,
    package: &DBPF<'_>,
    base_key: &str,
) -> String {
    if matches!(source_type, "downloads" | "dcbackup" | "dccache") {
        let logical_name = selection_output_stem(package, base_key);
        if !logical_name.trim().is_empty() && logical_name != "resource" {
            return logical_name;
        }
    }
    result_display_name(source_path)
}

fn mods_output_relative_dir(mods_folder: &Path, source: &Path) -> String {
    let parent = source
        .strip_prefix(mods_folder)
        .ok()
        .and_then(Path::parent)
        .unwrap_or_else(|| Path::new(""));
    let mut components = parent.components();
    let trimmed = match components.next() {
        Some(std::path::Component::Normal(first))
            if first.to_string_lossy().eq_ignore_ascii_case("Packages") =>
        {
            components.as_path()
        }
        _ => parent,
    };

    let relative = trimmed.to_string_lossy().replace('\\', "/");
    if relative.is_empty() {
        "Packages".to_string()
    } else {
        format!("Packages/{relative}")
    }
}

fn safe_manifest_package_file_name(name: &str) -> String {
    let file_name = Path::new(name)
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string());
    let stem = Path::new(&file_name)
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "Recovered CC".to_string());
    format!("{}.package", sanitize_file_name(&stem))
}

fn logical_package_file_name(name: &str) -> String {
    let mut stem = sanitize_file_name(name);
    if stem.to_ascii_lowercase().ends_with(".package") {
        stem.truncate(stem.len().saturating_sub(".package".len()));
        stem = sanitize_file_name(&stem);
    }
    format!("{stem}.package")
}

fn reliable_logical_package_file_name(logical_stem: &str, base_key: &str) -> Option<String> {
    let trimmed = logical_stem.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("resource") {
        return None;
    }

    if let Ok(parts) = parse_key(first_compound_key(base_key)) {
        let technical_fallback = sanitize_file_name(&format!(
            "{}-{:016X}",
            kind_from_type(parts.resource_type),
            parts.instance
        ));
        if trimmed.eq_ignore_ascii_case(&technical_fallback) {
            return None;
        }
    }

    Some(logical_package_file_name(trimmed))
}

fn physical_package_file_name(source_path: &Path) -> Option<String> {
    matches!(
        path_extension_lower(source_path).as_deref(),
        Some("package")
    )
    .then(|| {
        source_path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
    })
    .flatten()
    .filter(|name| !name.trim().is_empty())
}

fn preferred_package_output_file_name(
    source_path: &Path,
    logical_stem: &str,
    base_key: &str,
    output_mode: &str,
    prefer_logical: bool,
) -> String {
    let logical = reliable_logical_package_file_name(logical_stem, base_key);

    if prefer_logical || output_mode == "clone" {
        if let Some(name) = logical.as_ref() {
            return name.clone();
        }
    }

    if let Some(name) = physical_package_file_name(source_path) {
        return name;
    }

    if let Some(name) = logical {
        return name;
    }

    logical_package_file_name(logical_stem)
}

fn meaningful_packaged_file_name(value: &str) -> Option<String> {
    let stem = Path::new(value).file_stem()?.to_string_lossy().trim().to_string();
    let compact = stem.trim_start_matches("0x").replace('-', "");
    if stem.is_empty() || (compact.len() >= 16 && compact.chars().all(|c| c.is_ascii_hexdigit())) {
        return None;
    }
    let clean = sanitize_file_name(&stem);
    (clean != "resource").then_some(clean)
}

/// Resolve manifest names once per DBPF, not once for every CC in DCCache.
/// Never attach an ambiguous collection title to unrelated resources.
fn container_manifest_titles(package: &DBPF<'_>, language: &str) -> HashMap<String, String> {
    let kind = ResourceType::XMLManifest.to_u32().unwrap();
    let manifests = package.files.iter()
        .filter(|entry| entry.resource_type == kind)
        .collect::<Vec<_>>();
    if manifests.is_empty() {
        return HashMap::new();
    }

    let logical = build_logical_items(package);
    let mut names = HashMap::new();
    let title_of = |entry: &DBPFEntry<'_>| {
        std::str::from_utf8(entry.data()).ok()
            .and_then(|xml| parse_manifest(xml).ok())
            .and_then(|manifest| manifest.best_name(language))
            .map(|value| sanitize_file_name(&value))
            .filter(|value| value != "resource")
    };
    if manifests.len() == 1 && logical.len() == 1 {
        if let Some(name) = title_of(manifests[0]) {
            names.insert(logical[0].key.clone(), name);
        }
        return names;
    }

    // Only trust a nonzero group when exactly one logical CC and one manifest
    // share that group. Group 0 is commonly shared by unrelated resources.
    let mut logical_group_counts = HashMap::<u32, usize>::new();
    let mut manifest_group_counts = HashMap::<u32, usize>::new();
    for item in &logical {
        if let Ok(parts) = parse_key(first_compound_key(&item.key)) {
            *logical_group_counts.entry(parts.resource_group).or_default() += 1;
        }
    }
    for entry in &manifests {
        *manifest_group_counts.entry(entry.resource_group).or_default() += 1;
    }
    for item in &logical {
        let Ok(parts) = parse_key(first_compound_key(&item.key)) else { continue };
        let group = parts.resource_group;
        if group == 0 || logical_group_counts.get(&group) != Some(&1)
            || manifest_group_counts.get(&group) != Some(&1) {
            continue;
        }
        if let Some(entry) = manifests.iter().find(|entry| entry.resource_group == group) {
            if let Some(name) = title_of(entry) {
                names.insert(item.key.clone(), name);
            }
        }
    }
    names
}

fn apply_item_manifest_name(
    names: &HashMap<String, String>,
    key: &str,
    found: &mut FoundPackage,
) -> bool {
    if let Some(name) = names.get(key) {
        found.output_file_name = logical_package_file_name(name);
        found.name = name.clone();
        true
    } else {
        false
    }
}

fn build_found_item(
    source_path: &Path,
    source_type: &str,
    output_mode: &str,
    output_rel_dir: &str,
    package: &DBPF<'_>,
    item: &ResourceItem,
    merge_manifest: Option<&MergeManifest>,
) -> FoundPackage {
    let manifest_package =
        merge_manifest.and_then(|manifest| manifest.package_for_selected_keys(&[item.key.clone()]));
    let effective_output_mode = if manifest_package.is_some() {
        "clone"
    } else {
        output_mode
    };

    let display_name = manifest_package
        .map(|original| {
            Path::new(&original.name)
                .file_stem()
                .map(|value| value.to_string_lossy().to_string())
                .unwrap_or_else(|| original.name.clone())
        })
        .unwrap_or_else(|| {
            source_result_display_name(source_type, source_path, package, &item.key)
        });

    let logical_stem = item_display_name(package, item);
    let output_file_name = if let Some(original) = manifest_package {
        safe_manifest_package_file_name(&original.name)
    } else {
        preferred_package_output_file_name(
            source_path,
            &logical_stem,
            &item.key,
            effective_output_mode,
            true,
        )
    };

    let selected_keys = manifest_package
        .map(|original| {
            original
                .resources
                .iter()
                .map(|resource| resource.key.clone())
                .collect()
        })
        .unwrap_or_else(|| vec![item.key.clone()]);
    let preview_key = manifest_package
        .and_then(|original| {
            original
                .anchors
                .iter()
                .find(|anchor| item.key.split("||").any(|key| key == anchor.key))
                .map(|anchor| anchor.key.clone())
                .or_else(|| original.anchors.first().map(|anchor| anchor.key.clone()))
        })
        .or_else(|| Some(first_compound_key(&item.key).to_string()));
    let details = manifest_package
        .map(|original| format!("{} | Merge Manifest: {}", item.details, original.name))
        .unwrap_or_else(|| item.details.clone());

    FoundPackage {
        id: format!(
            "{}|{}|{}|{}",
            source_type,
            normalized_path_key(source_path),
            effective_output_mode,
            item.key
        ),
        name: display_name,
        path: source_path.display().to_string(),
        container_path: source_path.display().to_string(),
        source_type: source_type.to_string(),
        output_mode: effective_output_mode.to_string(),
        output_rel_dir: output_rel_dir.to_string(),
        output_file_name,
        selected_keys,
        preview_key,
        details,
        usage_label: item.usage_label.clone(),
        content_categories: item.content_categories.clone(),
        preserve_selected_keys: manifest_package.is_some(),
    }
}

fn build_found_file_candidate(
    source_path: &Path,
    source_type: &str,
    output_mode: &str,
    output_rel_dir: &str,
    package: &DBPF<'_>,
    matches: &[String],
) -> Option<FoundPackage> {
    let first = matches.first()?;
    let display_name = source_result_display_name(source_type, source_path, package, first);
    let logical_stem = selection_output_stem(package, first);
    let output_file_name = preferred_package_output_file_name(
        source_path,
        &logical_stem,
        first,
        output_mode,
        !source_type.eq_ignore_ascii_case("mods"),
    );

    Some(FoundPackage {
        id: format!(
            "{}|{}|{}|file",
            source_type,
            normalized_path_key(source_path),
            output_mode
        ),
        name: display_name,
        path: source_path.display().to_string(),
        container_path: source_path.display().to_string(),
        source_type: source_type.to_string(),
        output_mode: output_mode.to_string(),
        output_rel_dir: output_rel_dir.to_string(),
        output_file_name,
        selected_keys: matches.to_vec(),
        preview_key: Some(first_compound_key(first).to_string()),
        details: format!("{} matching TGIs", matches.len()),
        usage_label: None,
        content_categories: {
            let name_map = package_resource_names(package);
            content_categories_for_keys(package, matches, &name_map)
        },
        preserve_selected_keys: false,
    })
}

fn deduplicate_detected_candidates(candidates: Vec<DetectedCandidate>) -> Vec<FoundPackage> {
    let installed_source = |source: &str| matches!(source, "dcbackup" | "dccache");
    let same_logical_content = |higher: &DetectedCandidate, lower: &DetectedCandidate| {
        let shares_identifier = higher.logical_identities.iter().any(|identity| {
            lower
                .logical_identities
                .iter()
                .any(|candidate_identity| candidate_identity == identity)
        });
        let shares_fingerprint = higher
            .content_fingerprint
            .as_ref()
            .zip(lower.content_fingerprint.as_ref())
            .map(|(higher, lower)| higher == lower)
            .unwrap_or(false);
        shares_identifier || shares_fingerprint
    };

    let suppressed = candidates
        .iter()
        .enumerate()
        .filter(|(_, lower)| installed_source(&lower.found.source_type))
        .filter(|(_, lower)| {
            candidates.iter().any(|higher| {
                source_priority(&higher.found.source_type)
                    < source_priority(&lower.found.source_type)
                    && same_logical_content(higher, lower)
            })
        })
        .map(|(idx, _)| idx)
        .collect::<HashSet<_>>();

    let candidates = candidates
        .into_iter()
        .enumerate()
        .filter(|(idx, _)| !suppressed.contains(idx))
        .map(|(_, candidate)| candidate)
        .collect::<Vec<_>>();

    let mut winners: HashMap<String, usize> = HashMap::new();

    for (candidate_idx, candidate) in candidates.iter().enumerate() {
        for identity in &candidate.logical_identities {
            match winners.get(identity).copied() {
                Some(existing_idx)
                    if !preferred_candidate(&candidates[existing_idx].found, &candidate.found) => {}
                _ => {
                    winners.insert(identity.clone(), candidate_idx);
                }
            }
        }
    }

    let mut selected_indices = winners.into_values().collect::<HashSet<_>>();
    selected_indices.extend(
        candidates
            .iter()
            .enumerate()
            .filter(|(_, candidate)| candidate.logical_identities.is_empty())
            .map(|(idx, _)| idx),
    );

    let mut seen_ids = HashSet::new();
    let items = candidates
        .into_iter()
        .enumerate()
        .filter(|(idx, _)| selected_indices.contains(idx))
        .map(|(_, candidate)| candidate.found)
        .filter(|found| seen_ids.insert(found.id.clone()))
        .collect::<Vec<_>>();

    // One package can match through several CASP variants (age/gender)
    // that share the same display name and category, which listed the
    // same CC repeatedly (e.g. "UnderwearAccessories" three times from
    // one package). Merge those rows into one item carrying every
    // matched key, so the package is listed and copied once.
    let mut merged: Vec<FoundPackage> = Vec::new();
    let mut merged_index: HashMap<String, usize> = HashMap::new();
    for item in items {
        let group_key = format!(
            "{}|{}|{}|{}|{}|{}",
            item.source_type,
            normalized_path_key(Path::new(&item.path)),
            item.name.to_lowercase(),
            item.output_mode,
            item.output_rel_dir,
            item.content_categories.join(",")
        );
        match merged_index.get(&group_key).copied() {
            Some(index) => {
                let existing = &mut merged[index];
                for key in item.selected_keys {
                    if !existing.selected_keys.contains(&key) {
                        existing.selected_keys.push(key);
                    }
                }
            }
            None => {
                merged_index.insert(group_key, merged.len());
                merged.push(item);
            }
        }
    }
    merged.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    merged
}

fn scan_package_container(
    path: &Path,
    source_type: &str,
    output_rel_dir: &str,
    force_clone: bool,
    aggregate_by_file: bool,
    find_keys: &HashSet<String>,
    results: &mut Vec<DetectedCandidate>,
    mut saved_sim_candidates: Option<&mut Vec<SavedSimCandidate>>,
    language: &str,
) {
    let path_str = path.to_string_lossy().to_string();
    let Ok(package_bytes) = read_dbpf_bytes(&path_str) else {
        return;
    };
    let Ok(package) = DBPF::new(&package_bytes) else {
        return;
    };
    let all_keys = collect_all_package_keys(&package);
    let merge_manifest = read_from_dbpf(&package)
        .ok()
        .flatten()
        .filter(|manifest| manifest.validate_keys(&all_keys).is_ok());

    if aggregate_by_file && merge_manifest.is_none() {
        let matches = exact_matched_keys(&package, find_keys);
        if matches.is_empty() {
            return;
        }
        let manifest_titles = if matches!(source_type, "dccache" | "dcbackup") {
            container_manifest_titles(&package, language)
        } else {
            HashMap::new()
        };
        if let Some(mut candidate) = build_found_file_candidate(
            path,
            source_type,
            if force_clone { "clone" } else { "copy" },
            output_rel_dir,
            &package,
            &matches,
        ) {
            if matches!(source_type, "dccache" | "dcbackup") && matches.len() == 1 {
                apply_item_manifest_name(&manifest_titles, &matches[0], &mut candidate);
            }
            if let Some(candidates) = saved_sim_candidates.as_deref_mut() {
                candidates.push(SavedSimCandidate {
                    found: candidate,
                    all_keys: all_keys.clone(),
                    matched_keys: matches.into_iter().collect(),
                });
            } else {
                results.push(DetectedCandidate {
                    found: candidate,
                    logical_identities: logical_identities_from_keys(&matches),
                    content_fingerprint: logical_content_fingerprint(&package, &matches),
                });
            }
        }
        return;
    }

    let matches = matched_logical_items(&package, find_keys);
    if matches.is_empty() {
        return;
    }

    let logical_total = build_logical_items(&package).len();
    let clone_mode = force_clone || logical_total > 1 || matches.len() > 1;
    let manifest_titles = if matches!(source_type, "dccache" | "dcbackup") && merge_manifest.is_none() {
        container_manifest_titles(&package, language)
    } else {
        HashMap::new()
    };

    for item in matches {
        let mut candidate = build_found_item(
            path,
            source_type,
            if clone_mode { "clone" } else { "copy" },
            output_rel_dir,
            &package,
            &item,
            merge_manifest.as_ref(),
        );
        if matches!(source_type, "dccache" | "dcbackup") && merge_manifest.is_none() {
            apply_item_manifest_name(&manifest_titles, &item.key, &mut candidate);
        }
        let matched_keys = expand_compound_keys(&HashSet::from([item.key.clone()]));
        if let Some(candidates) = saved_sim_candidates.as_deref_mut() {
            candidates.push(SavedSimCandidate {
                found: candidate,
                all_keys: all_keys.clone(),
                matched_keys,
            });
        } else {
            results.push(DetectedCandidate {
                found: candidate,
                logical_identities: logical_identities_for_key(&item.key),
                content_fingerprint: logical_content_fingerprint(&package, &[item.key.clone()]),
            });
        }
    }
}

/// Count actual embedded DBPF packages rather than thumbnails/PNG attachments.
fn sims3pack_dbpf_count(path: &Path, pack: &sims3_pack::ts3pack::Sims3Pack) -> usize {
    let Ok(mut file) = File::open(path) else { return 0 };
    pack.packaged_files.iter().filter(|item| {
        if item.length < 4 { return false; }
        let Some(offset) = pack.xml_offset.checked_add(item.offset) else { return false };
        let mut signature = [0u8; 4];
        file.seek(SeekFrom::Start(offset)).is_ok()
            && file.read_exact(&mut signature).is_ok()
            && &signature == b"DBPF"
    }).count()
}

fn scan_downloads_container(
    path: &Path,
    _aggregate_by_file: bool,
    find_keys: &HashSet<String>,
    results: &mut Vec<DetectedCandidate>,
    saved_sim_candidates: Option<&mut Vec<SavedSimCandidate>>,
    language: &str,
) {
    let Ok(sims3pack) = read_sims3pack(path) else {
        return;
    };
    let mut saved_sim_candidates = saved_sim_candidates;
    let multi_file_pack = sims3pack_dbpf_count(path, &sims3pack) > 1;

    for packaged in sims3pack.packaged_files.iter().filter(|pf| pf.length > 0) {
        let Ok(payload) = read_packaged_payload(path, &sims3pack, packaged) else {
            continue;
        };
        let Ok(package) = DBPF::new(&payload) else {
            continue;
        };

        let all_keys = collect_all_package_keys(&package);
        let merge_manifest = read_from_dbpf(&package)
            .ok()
            .flatten()
            .filter(|manifest| manifest.validate_keys(&all_keys).is_ok());
        let manifest_titles = if multi_file_pack && merge_manifest.is_none() {
            container_manifest_titles(&package, language)
        } else {
            HashMap::new()
        };
        let embedded_logical_count = if multi_file_pack { build_logical_items(&package).len() } else { 0 };
        for item in matched_logical_items(&package, find_keys) {
            let mut candidate = build_found_item(
                path,
                "downloads",
                "clone",
                "Packages",
                &package,
                &item,
                merge_manifest.as_ref(),
            );
            if multi_file_pack && merge_manifest.is_none() {
                let from_manifest = apply_item_manifest_name(&manifest_titles, &item.key, &mut candidate);
                if !from_manifest && embedded_logical_count == 1
                    && reliable_logical_package_file_name(
                        &selection_output_stem(&package, &item.key),
                        &item.key,
                    ).is_none()
                {
                    if let Some(name) = meaningful_packaged_file_name(&packaged.name) {
                        candidate.name = name.clone();
                        candidate.output_file_name = logical_package_file_name(&name);
                    }
                }
            }
            candidate.details = format!("{} | Sims3Pack: {}", item.details, packaged.name);

            let matched_keys = expand_compound_keys(&HashSet::from([item.key.clone()]));
            if let Some(candidates) = saved_sim_candidates.as_deref_mut() {
                candidates.push(SavedSimCandidate {
                    found: candidate,
                    all_keys: all_keys.clone(),
                    matched_keys,
                });
            } else {
                results.push(DetectedCandidate {
                    logical_identities: logical_identities_for_key(&item.key),
                    content_fingerprint: logical_content_fingerprint(&package, &[item.key.clone()]),
                    found: candidate,
                });
            }
        }
    }
}

fn reserve_unique_path(path: &Path, reserved: &mut HashSet<String>) -> PathBuf {
    let mut candidate = path.to_path_buf();
    let mut attempt = 1usize;

    loop {
        let key = normalized_path_key(&candidate);
        if reserved.insert(key) {
            return candidate;
        }

        let stem = candidate
            .file_stem()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());
        let ext = candidate
            .extension()
            .map(|value| value.to_string_lossy().to_string());
        let file_name = match &ext {
            Some(ext) if !ext.is_empty() => format!("{stem} ({attempt}).{ext}"),
            _ => format!("{stem} ({attempt})"),
        };
        candidate = candidate.with_file_name(file_name);
        attempt += 1;
    }
}

fn clone_download_item_to_path(item: &FoundPackage, output_path: &Path) -> Result<(), String> {
    let sims3pack = read_sims3pack(&item.path).map_err(|e| e.to_string())?;
    let selected =
        expand_compound_keys(&item.selected_keys.iter().cloned().collect::<HashSet<_>>());

    let temp_root = temporary_output_root()?;
    let result = (|| -> Result<(), String> {
        for (index, packaged) in sims3pack
            .packaged_files
            .iter()
            .filter(|pf| pf.length > 0)
            .enumerate()
        {
            let payload_bytes = read_packaged_payload(&item.path, &sims3pack, packaged)
                .map_err(|e| e.to_string())?;
            let Ok(package) = DBPF::new(&payload_bytes) else {
                continue;
            };

            let contains_selection = package
                .files
                .iter()
                .any(|entry| selected.contains(&key_string(entry)));
            if !contains_selection {
                continue;
            }

            let temp_package = temp_root.join(format!("embedded-{index}.package"));
            std::fs::write(&temp_package, &payload_bytes).map_err(|e| e.to_string())?;
            let payload = ExportSelectionPayload {
                package_path: temp_package.display().to_string(),
                destination_folder: output_path
                    .parent()
                    .unwrap_or_else(|| Path::new(""))
                    .display()
                    .to_string(),
                selected_keys: item.selected_keys.clone(),
                include_thumbnails: true,
                enable_compression: false,
                create_clone_package: true,
            };
            create_clone_package_single(&payload, output_path)?;
            return Ok(());
        }

        Err(format!(
            "Could not locate the selected CC inside Sims3Pack: {}",
            item.path
        ))
    })();

    let _ = std::fs::remove_dir_all(&temp_root);
    result
}

fn clone_item_to_path(item: &FoundPackage, output_path: &Path) -> Result<(), String> {
    if item.source_type == "downloads"
        && matches!(
            path_extension_lower(Path::new(&item.container_path)).as_deref(),
            Some("sims3pack")
        )
    {
        return clone_download_item_to_path(item, output_path);
    }

    let payload = ExportSelectionPayload {
        package_path: item.container_path.clone(),
        destination_folder: output_path
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .display()
            .to_string(),
        selected_keys: item.selected_keys.clone(),
        include_thumbnails: true,
        enable_compression: false,
        create_clone_package: true,
    };
    create_clone_package_single(&payload, output_path)?;
    Ok(())
}

fn collect_runtime_package_keys(package: &DBPF<'_>) -> HashSet<String> {
    package
        .files
        .iter()
        .filter(|entry| {
            entry.resource_type != TYPE_KEY
                && entry.resource_type != ResourceType::XMLManifest.to_u32().unwrap()
        })
        .map(key_string)
        .filter(|key| !is_null_key_string(key))
        .collect()
}

fn should_extract_merged_copy_item(
    item: &FoundPackage,
    input_keys: Option<&HashSet<String>>,
) -> Result<bool, String> {
    if item.source_type != "mods"
        || item.output_mode != "copy"
        || !matches!(
            path_extension_lower(Path::new(&item.container_path)).as_deref(),
            Some("package")
        )
    {
        return Ok(false);
    }

    let Some(input_keys) = input_keys else {
        return Ok(false);
    };

    let package_bytes = read_dbpf_bytes(&item.container_path)?;
    let package =
        DBPF::new(&package_bytes).map_err(|e| format!("Invalid DBPF container: {e:?}"))?;
    let seed_keys = exact_matched_keys(&package, input_keys)
        .into_iter()
        .collect::<HashSet<_>>();
    if seed_keys.is_empty() {
        return Ok(false);
    }
    let selected_runtime_keys = expand_selection_for_export(&package, &seed_keys, true)?
        .into_iter()
        .filter(|key| {
            parse_key(key)
                .map(|parts| {
                    parts.resource_type != TYPE_KEY
                        && parts.resource_type != ResourceType::XMLManifest.to_u32().unwrap()
                })
                .unwrap_or(false)
        })
        .collect::<HashSet<_>>();
    let all_runtime_keys = collect_runtime_package_keys(&package);

    Ok(!selected_runtime_keys.is_empty() && !all_runtime_keys.is_subset(&selected_runtime_keys))
}

fn copy_item_to_path(
    item: &FoundPackage,
    output_path: &Path,
    input_keys: Option<&HashSet<String>>,
) -> Result<(), String> {
    if should_extract_merged_copy_item(item, input_keys)? {
        let package_bytes = read_dbpf_bytes(&item.container_path)?;
        let package =
            DBPF::new(&package_bytes).map_err(|e| format!("Invalid DBPF container: {e:?}"))?;
        let seed_keys = exact_matched_keys(&package, input_keys.unwrap())
            .into_iter()
            .collect::<HashSet<_>>();
        let payload = ExportSelectionPayload {
            package_path: item.container_path.clone(),
            destination_folder: output_path
                .parent()
                .unwrap_or_else(|| Path::new(""))
                .display()
                .to_string(),
            selected_keys: seed_keys.into_iter().collect(),
            include_thumbnails: true,
            enable_compression: false,
            create_clone_package: true,
        };
        create_clone_package_single(&payload, output_path)?;
    } else {
        std::fs::copy(&item.path, output_path).map_err(|e| {
            format!(
                "Could not copy '{}' to '{}': {}",
                item.path,
                output_path.display(),
                e
            )
        })?;
    }

    Ok(())
}

fn prepare_output_tree(
    root: &Path,
    items: &[FoundPackage],
    input_keys: Option<&HashSet<String>>,
) -> Result<(), String> {
    create_dir_all(root)
        .map_err(|e| format!("Could not create export folder '{}': {}", root.display(), e))?;
    let mut reserved_paths = HashSet::new();
    let mut planned = Vec::with_capacity(items.len());

    for item in items {
        check_cancelled()?;
        let desired = root.join(&item.output_rel_dir).join(&item.output_file_name);
        let target = reserve_unique_path(&desired, &mut reserved_paths);
        if let Some(parent) = target.parent() {
            create_dir_all(parent).map_err(|e| {
                format!(
                    "Could not create export subfolder '{}': {}",
                    parent.display(),
                    e
                )
            })?;
        }
        planned.push((item, target));
    }

    let mut clone_groups: BTreeMap<String, Vec<(&FoundPackage, PathBuf)>> = BTreeMap::new();

    for (item, target) in planned {
        check_cancelled()?;
        let is_sims3pack = item.source_type == "downloads"
            && matches!(
                path_extension_lower(Path::new(&item.container_path)).as_deref(),
                Some("sims3pack")
            );

        if item.output_mode == "clone" && !is_sims3pack {
            clone_groups
                .entry(normalized_path_key(Path::new(&item.container_path)))
                .or_default()
                .push((item, target));
            continue;
        }

        if item.output_mode == "copy" {
            copy_item_to_path(item, &target, input_keys)?;
        } else {
            clone_item_to_path(item, &target)?;
        }
    }

    for group in clone_groups.into_values() {
        let Some((first, _)) = group.first() else {
            continue;
        };
        let package_bytes = read_dbpf_bytes(&first.container_path)?;
        let package =
            DBPF::new(&package_bytes).map_err(|e| format!("Invalid DBPF container: {e:?}"))?;
        let source_package =
            WritablePackage::load(&first.container_path).map_err(|e| e.to_string())?;
        let mut source_file = File::open(&first.container_path).map_err(|e| e.to_string())?;

        for (item, target) in group {
            check_cancelled()?;
            create_clone_package_from_loaded(
                &package,
                &source_package,
                &mut source_file,
                &item.selected_keys,
                true,
                false,
                &target,
            )?;
        }
    }

    Ok(())
}

fn usage_context_output_prefix(context: &UsageContext) -> String {
    match context {
        UsageContext::Sim {
            sim_id,
            sim_name,
            household_name,
            is_npc,
            ..
        } => {
            let sim_name = unique_fallback_name(sim_name, *sim_id, "Sim");
            if *is_npc {
                format!("Packages/NPC/{sim_name}")
            } else if let Some(household_name) = household_name
                .as_ref()
                .map(|name| sanitize_file_name(name))
                .filter(|name| !name.is_empty() && name != "resource")
            {
                format!("Packages/Household {household_name}/{sim_name}")
            } else {
                format!("Packages/{sim_name}")
            }
        }
        UsageContext::HouseholdObjects {
            household_id,
            household_name,
            ..
        } => {
            let household_name = unique_fallback_name(household_name, *household_id, "Household");
            format!("Packages/Household {household_name}/Household Objects")
        }
        UsageContext::CommunityLot {
            lot_id, lot_name, ..
        } => {
            let lot_name = unique_fallback_name(lot_name, *lot_id, "Lot");
            format!("Packages/Community Lots/{lot_name}")
        }
        UsageContext::ResidentialLot {
            lot_id, lot_name, ..
        } => {
            let lot_name = unique_fallback_name(lot_name, *lot_id, "Lot");
            format!("Packages/Residential Lots/{lot_name}")
        }
        UsageContext::World { world_name, .. } => {
            let world_name = sanitize_file_name(world_name);
            format!("Packages/{world_name} CCs")
        }
        UsageContext::Unresolved => "Packages/Unresolved".to_string(),
    }
}

fn usage_relative_dir(context: &UsageContext, existing_rel_dir: &str) -> String {
    let prefix = usage_context_output_prefix(context);
    let tail = existing_rel_dir
        .strip_prefix("Packages/")
        .or_else(|| existing_rel_dir.strip_prefix("Packages"))
        .unwrap_or(existing_rel_dir)
        .trim_matches('/')
        .trim_matches('\\');

    // Source-storage buckets are useful in the normal export tree, but they are
    // implementation details once the user explicitly asks for usage-based output.
    // Keep meaningful Mods subfolders (Hair, Clothing, etc.) while dropping the
    // DCBackup/DCCache/Downloads source labels from inside Sim/World contexts.
    let tail = if matches!(
        tail.to_ascii_lowercase().as_str(),
        "packages (dcbackup)" | "packages (dccache)" | "downloads"
    ) {
        ""
    } else {
        tail
    };

    if tail.is_empty() {
        prefix
    } else {
        format!("{prefix}/{tail}")
    }
}

fn apply_usage_contexts_to_found_items(
    items: Vec<FoundPackage>,
    usage_data: &InputUsageData,
) -> Vec<FoundPackage> {
    let by_key = usage_by_key(&usage_data.usage);
    let mut expanded = Vec::new();
    for item in items {
        let contexts = usage_contexts_for_keys(&item.selected_keys, &by_key);
        if contexts.is_empty() {
            let mut unresolved = item.clone();
            let usage_label = usage_context_label(&UsageContext::Unresolved);
            unresolved.id = format!(
                "{}|usage|{}",
                item.id,
                usage_context_key(&UsageContext::Unresolved)
            );
            unresolved.output_rel_dir =
                usage_relative_dir(&UsageContext::Unresolved, &item.output_rel_dir);
            unresolved.details = format!("{} | Usage: {}", item.details, usage_label);
            unresolved.usage_label = Some(usage_label);
            expanded.push(unresolved);
            continue;
        }
        // One physical .package must not be copied repeatedly merely because
        // multiple Sims/lots share it. Clones with distinct dependency sets
        // still need separate context-specific outputs.
        if contexts.len() > 1 && (item.output_mode != "clone" || item.preserve_selected_keys) {
            let mut labels: Vec<String> = contexts.iter()
                .map(|(context, _)| usage_context_label(context))
                .collect();
            labels.sort();
            labels.dedup();
            let combined_label = labels.join(" · ");
            let mut shared = item.clone();
            shared.id = format!("{}|usage|shared", item.id);
            let unresolved = usage_relative_dir(&UsageContext::Unresolved, &item.output_rel_dir);
            shared.output_rel_dir = unresolved.replacen("Packages/Unresolved", "Packages/Shared CC", 1);
            shared.details = format!("{} | Usage: {}", item.details, combined_label);
            shared.usage_label = Some(combined_label);
            expanded.push(shared);
            continue;
        }
        for (context, context_keys) in contexts {
            let mut scoped = item.clone();
            let usage_label = usage_context_label(&context);
            scoped.id = format!("{}|usage|{}", item.id, usage_context_key(&context));
            scoped.output_rel_dir = usage_relative_dir(&context, &item.output_rel_dir);
            if !item.preserve_selected_keys
                && item.selected_keys.len() > 1
                && !context_keys.is_empty()
            {
                scoped.selected_keys = context_keys;
            }
            scoped.details = format!("{} | Usage: {}", item.details, usage_label);
            scoped.usage_label = Some(usage_label);
            expanded.push(scoped);
        }
    }
    expanded.sort_by(|a, b| {
        a.output_rel_dir
            .to_lowercase()
            .cmp(&b.output_rel_dir.to_lowercase())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    expanded
}

fn zip_tree(root: &Path, zip_path: &Path) -> Result<(), String> {
    let base = root.parent().unwrap_or(root);
    let file = File::create(zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = FileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    for entry in WalkDir::new(root)
        .into_iter()
        .filter_map(|entry| entry.ok())
    {
        check_cancelled()?;
        if !entry.path().is_file() {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(base)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = std::fs::read(entry.path()).map_err(|e| e.to_string())?;
        zip.start_file(rel, options).map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }

    check_cancelled()?;
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn output_base_name(input_path: &str) -> String {
    let path = Path::new(input_path);
    household_package_output_name(path).unwrap_or_else(|| {
        path.file_stem()
            .map(|value| value.to_string_lossy().to_string())
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "Output".to_string())
    })
}

fn output_folder_path(destination: &str, input_path: &str) -> PathBuf {
    PathBuf::from(destination).join(output_base_name(input_path))
}

fn copy_library_input_file(root: &Path, input_file: &str) -> Result<(), String> {
    let source = Path::new(input_file);
    if !source.is_file() {
        return Err(format!("Library source file does not exist: {}", source.display()));
    }

    let extension = path_extension_lower(source);
    let rel_dir = match extension.as_deref() {
        Some("sim") => "SavedSims",
        Some("package") => "Library",
        _ => return Ok(()),
    };

    let file_name = source
        .file_name()
        .ok_or_else(|| format!("Library source file has no filename: {}", source.display()))?;
    let target_dir = root.join(rel_dir);
    create_dir_all(&target_dir).map_err(|e| {
        format!(
            "Could not create Library export folder '{}': {}",
            target_dir.display(),
            e
        )
    })?;
    let target = target_dir.join(file_name);
    std::fs::copy(source, &target).map_err(|e| {
        format!(
            "Could not copy Library source '{}' to '{}': {}",
            source.display(),
            target.display(),
            e
        )
    })?;
    Ok(())
}

fn output_zip_path(destination: &str, input_path: &str) -> PathBuf {
    PathBuf::from(destination).join(format!("{}.zip", output_base_name(input_path)))
}

fn temporary_output_root() -> Result<PathBuf, String> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    let root = std::env::temp_dir().join(format!("veiga_s3cc_packer_{nonce}"));
    create_dir_all(&root).map_err(|e| e.to_string())?;
    Ok(root)
}

fn preview_from_package(package: &DBPF<'_>, key: Option<&str>) -> Option<String> {
    let parsed = key.and_then(|value| parse_key(value).ok());
    if let Some(parts) = parsed {
        if let Some(found) = find_preview_base64(package, parts) {
            return Some(found);
        }
    }
    package.files.iter().find_map(|entry| {
        let data = entry.data();
        if is_valid_png(data) {
            Some(STANDARD.encode(data))
        } else {
            None
        }
    })
}

fn preview_from_package_with_thumbnail_cache(
    package: &DBPF<'_>,
    key: Option<&str>,
    thumbnails_dir: Option<&Path>,
) -> Option<String> {
    if let Some(found) = preview_from_package(package, key) {
        return Some(found);
    }

    let parts = key.and_then(|value| parse_key(value).ok())?;
    let thumbnails_dir = thumbnails_dir?;
    external_thumbnail_base64_from_dir(thumbnails_dir, parts)
}

#[tauri::command]
pub fn detect_sims3_sources(
    app: AppHandle,
    root_hint: Option<String>,
) -> Result<Sims3SourcesResult, String> {
    Ok(detect_sims3_sources_inner(&app, root_hint.as_deref()))
}

#[tauri::command]
fn verify_non_sim_ccs_legacy(
    app: &AppHandle,
    payload: &VerifyPayload,
) -> Result<VerifyResult, String> {
    let find_keys = input_match_keys(&payload.input_file)?;
    if find_keys.is_empty() {
        emit_progress(
            app,
            100,
            "No compatible resources were found in the selected file.",
        );
        return Ok(VerifyResult {
            items: Vec::new(),
            stats: verify_stats_for_items(&find_keys, &[], 0, None),
        });
    }

    let mut results = Vec::new();
    emit_progress(app, 10, "Reading the selected Sim or Lot...");

    // Collect every file first so the running count has a real total, like the
    // Manager's "X / Y" package counter.
    let mods_files = payload
        .mods_folder
        .as_deref()
        .map(|folder| collect_scan_files(folder, &["package"]))
        .unwrap_or_default();
    let downloads_files = if source_is_enabled(payload, "downloads") {
        payload
            .downloads_folder
            .as_deref()
            .filter(|folder| Path::new(folder).is_dir())
            .map(|folder| collect_scan_files(folder, &["sims3pack"]))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let dcbackup_files = if source_is_enabled(payload, "dcbackup") {
        payload
            .dcbackup_folder
            .as_deref()
            .filter(|folder| Path::new(folder).is_dir())
            .map(|folder| collect_scan_files(folder, &["package"]))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let dccache_files = if source_is_enabled(payload, "dccache") {
        payload
            .dccache_folder
            .as_deref()
            .filter(|folder| Path::new(folder).is_dir())
            .map(|folder| collect_scan_files(folder, &["dbc", "ebc"]))
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let total_files =
        mods_files.len() + downloads_files.len() + dcbackup_files.len() + dccache_files.len();
    let processed = std::sync::atomic::AtomicUsize::new(0);
    check_cancelled()?;
    emit_scan_progress(app, 0, total_files, "Analyzing packages...");

    if let (Some(mods_folder), false) = (payload.mods_folder.as_deref(), mods_files.is_empty()) {
        scan_files_parallel_counted(
            mods_files,
            &mut results,
            app,
            &processed,
            total_files,
            "Scanning Mods/Packages...",
            |path, results, saved| {
                let relative_dir = mods_output_relative_dir(Path::new(mods_folder), path);
                scan_package_container(
                    path,
                    "mods",
                    &relative_dir,
                    false,
                    false,
                    &find_keys,
                    results,
                    saved,
                    &payload.language,
                );
            },
        );
    }

    check_cancelled()?;
    if !downloads_files.is_empty() {
        scan_files_parallel_counted(
            downloads_files,
            &mut results,
            app,
            &processed,
            total_files,
            "Scanning Downloads...",
            |path, results, saved| {
                scan_downloads_container(path, false, &find_keys, results, saved, &payload.language);
            },
        );
    }

    check_cancelled()?;
    if !dcbackup_files.is_empty() {
        scan_files_parallel_counted(
            dcbackup_files,
            &mut results,
            app,
            &processed,
            total_files,
            "Scanning DCBackup...",
            |path, results, saved| {
                scan_package_container(
                    path,
                    "dcbackup",
                    "Packages/Packages (DCBackup)",
                    false,
                    false,
                    &find_keys,
                    results,
                    saved,
                    &payload.language,
                );
            },
        );
    }

    check_cancelled()?;
    if !dccache_files.is_empty() {
        scan_files_parallel_counted(
            dccache_files,
            &mut results,
            app,
            &processed,
            total_files,
            "Scanning DCCache...",
            |path, results, saved| {
                scan_package_container(
                    path,
                    "dccache",
                    "Packages/Packages (DCCache)",
                    true,
                    false,
                    &find_keys,
                    results,
                    saved,
                    &payload.language,
                );
            },
        );
    }

    check_cancelled()?;
    let candidate_count = results.len();
    let items = deduplicate_detected_candidates(results);
    let stats = verify_stats_for_items(
        &find_keys,
        &items,
        candidate_count.saturating_sub(items.len()),
        None,
    );
    emit_scan_progress(app, total_files, total_files, "Done.");
    Ok(VerifyResult { items, stats })
}

#[tauri::command]
fn verify_saved_sim_ccs(app: &AppHandle, payload: &VerifyPayload) -> Result<VerifyResult, String> {
    let find_keys = input_match_keys(&payload.input_file)?;
    if find_keys.is_empty() {
        emit_progress(
            app,
            100,
            "No compatible resources were found in the selected file.",
        );
        return Ok(VerifyResult {
            items: Vec::new(),
            stats: verify_stats_for_items(&find_keys, &[], 0, None),
        });
    }

    let mut results = Vec::new();
    let mut saved_sim_candidates = Vec::new();
    emit_progress(app, 10, "Reading SavedSim dependency group...");

    if let Some(mods_folder) = payload.mods_folder.as_deref() {
        emit_progress(app, 25, "Scanning Mods/Packages...");
        let files = collect_scan_files(mods_folder, &["package"]);
        scan_files_parallel(files, &mut results, Some(&mut saved_sim_candidates), |path, results, saved| {

            let relative_dir = mods_output_relative_dir(Path::new(mods_folder), path);

            scan_package_container(
                path,
                "mods",
                &relative_dir,
                false,
                true,
                &find_keys,
                results,
                saved,
                &payload.language,
            );
        });
    }

    if source_is_enabled(payload, "downloads") {
        if let Some(downloads_folder) = payload.downloads_folder.as_deref() {
            if Path::new(downloads_folder).is_dir() {
                check_cancelled()?;
        emit_progress(app, 55, "Scanning Downloads...");
                let files = collect_scan_files(downloads_folder, &["sims3pack"]);
                scan_files_parallel(files, &mut results, Some(&mut saved_sim_candidates), |path, results, saved| {
                    scan_downloads_container(
                        path,
                        true,
                        &find_keys,
                        results,
                        saved,
                        &payload.language,
                    );
                });
            }
        }
    }

    if source_is_enabled(payload, "dcbackup") {
        if let Some(dcbackup_folder) = payload.dcbackup_folder.as_deref() {
            if Path::new(dcbackup_folder).is_dir() {
                check_cancelled()?;
        emit_progress(app, 72, "Scanning DCBackup...");
                let files = collect_scan_files(dcbackup_folder, &["package"]);
                scan_files_parallel(files, &mut results, Some(&mut saved_sim_candidates), |path, results, saved| {
                    scan_package_container(
                        path,
                        "dcbackup",
                        "Packages/Packages (DCBackup)",
                        false,
                        true,
                        &find_keys,
                        results,
                        saved,
                        &payload.language,
                    );
                });
            }
        }
    }

    if source_is_enabled(payload, "dccache") {
        if let Some(dccache_folder) = payload.dccache_folder.as_deref() {
            if Path::new(dccache_folder).is_dir() {
                check_cancelled()?;
        emit_progress(app, 88, "Scanning DCCache...");
                let files = collect_scan_files(dccache_folder, &["dbc", "ebc"]);
                scan_files_parallel(files, &mut results, Some(&mut saved_sim_candidates), |path, results, saved| {
                    scan_package_container(
                        path,
                        "dccache",
                        "Packages/Packages (DCCache)",
                        true,
                        true,
                        &find_keys,
                        results,
                        saved,
                        &payload.language,
                    );
                });
            }
        }
    }

    check_cancelled()?;
    let candidate_count_before_suppression = results.len() + saved_sim_candidates.len();
    for candidate in suppress_saved_sim_merged_candidates(saved_sim_candidates) {
        let logical_identities = logical_identities_from_keys(&candidate.found.selected_keys);
        results.push(DetectedCandidate {
            found: candidate.found,
            logical_identities,
            content_fingerprint: None,
        });
    }

    let items = deduplicate_detected_candidates(results);
    let stats = verify_stats_for_items(
        &find_keys,
        &items,
        candidate_count_before_suppression.saturating_sub(items.len()),
        None,
    );
    emit_progress(app, 100, "Done.");
    Ok(VerifyResult { items, stats })
}

fn verify_ccs_by_usage(app: &AppHandle, payload: &VerifyPayload) -> Result<VerifyResult, String> {
    emit_progress(app, 5, "Collecting usage contexts...");
    let usage_data = input_usage_data(&payload.input_file)?;
    if usage_data.all_keys.is_empty() {
        emit_progress(
            app,
            100,
            "No compatible resources were found in the selected file.",
        );
        return Ok(VerifyResult {
            items: Vec::new(),
            stats: verify_stats_for_items(&usage_data.all_keys, &[], 0, Some(&usage_data)),
        });
    }

    let legacy = VerifyPayload {
        input_file: payload.input_file.clone(),
        mods_folder: payload.mods_folder.clone(),
        downloads_folder: payload.downloads_folder.clone(),
        dcbackup_folder: payload.dcbackup_folder.clone(),
        dccache_folder: payload.dccache_folder.clone(),
        downloads_enabled: payload.downloads_enabled,
        dcbackup_enabled: payload.dcbackup_enabled,
        dccache_enabled: payload.dccache_enabled,
        organize_by_usage: false,
        language: payload.language.clone(),
    };

    let found = verify_non_sim_ccs_legacy(app, &legacy)?;
    let stats = verify_stats_for_items(
        &usage_data.all_keys,
        &found.items,
        found.stats.suppressed_candidates,
        Some(&usage_data),
    );
    let items = apply_usage_contexts_to_found_items(found.items, &usage_data);
    emit_progress(app, 100, "Done.");
    Ok(VerifyResult { items, stats })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VerifyRoute {
    Usage,
    SavedSim,
    Standard,
}

fn verify_route(payload: &VerifyPayload) -> VerifyRoute {
    if payload.organize_by_usage {
        VerifyRoute::Usage
    } else if matches!(
        path_extension_lower(Path::new(&payload.input_file)).as_deref(),
        Some("sim")
    ) {
        VerifyRoute::SavedSim
    } else {
        VerifyRoute::Standard
    }
}

#[tauri::command]
pub async fn verify_ccs(app: AppHandle, payload: VerifyPayload) -> Result<VerifyResult, String> {
    reset_cancel_requested();
    tauri::async_runtime::spawn_blocking(move || match verify_route(&payload) {
        VerifyRoute::Usage => verify_ccs_by_usage(&app, &payload),
        VerifyRoute::SavedSim => verify_saved_sim_ccs(&app, &payload),
        VerifyRoute::Standard => verify_non_sim_ccs_legacy(&app, &payload),
    })
    .await
    .map_err(|e| format!("Verification task failed: {e}"))?
}

#[tauri::command]
pub async fn export_ccs(payload: ExportPayload) -> Result<String, String> {
    reset_cancel_requested();
    tauri::async_runtime::spawn_blocking(move || export_ccs_inner(payload))
        .await
        .map_err(|e| format!("Export task failed: {e}"))?
}

fn export_ccs_inner(payload: ExportPayload) -> Result<String, String> {
    if payload.dest_folder.trim().is_empty() {
        return Err("Destination folder not selected.".to_string());
    }
    let root = output_folder_path(&payload.dest_folder, &payload.input_file);
    let input_keys = input_match_keys(&payload.input_file)?;
    prepare_output_tree(&root, &payload.selected_items, Some(&input_keys))?;
    if payload.include_input_file {
        copy_library_input_file(&root, &payload.input_file)?;
    }
    Ok(root.display().to_string())
}

#[tauri::command]
pub async fn zip_ccs(payload: ExportPayload) -> Result<String, String> {
    reset_cancel_requested();
    tauri::async_runtime::spawn_blocking(move || zip_ccs_inner(payload))
        .await
        .map_err(|e| format!("Zip task failed: {e}"))?
}

fn zip_ccs_inner(payload: ExportPayload) -> Result<String, String> {
    if payload.dest_folder.trim().is_empty() {
        return Err("Destination folder not selected.".to_string());
    }
    let base_name = output_base_name(&payload.input_file);
    let zip_path = output_zip_path(&payload.dest_folder, &payload.input_file);
    let temp_root = temporary_output_root()?;
    let staged_root = temp_root.join(&base_name);
    let result = (|| -> Result<(), String> {
        check_cancelled()?;
        let input_keys = input_match_keys(&payload.input_file)?;
        prepare_output_tree(&staged_root, &payload.selected_items, Some(&input_keys))?;
        check_cancelled()?;
        if payload.include_input_file {
            copy_library_input_file(&staged_root, &payload.input_file)?;
        }
        check_cancelled()?;
        zip_tree(&staged_root, &zip_path)
    })();
    let _ = std::fs::remove_dir_all(&temp_root);
    if let Err(error) = result {
        if error == OPERATION_CANCELLED {
            let _ = std::fs::remove_file(&zip_path);
        }
        return Err(error);
    }
    Ok(zip_path.display().to_string())
}

#[tauri::command]
pub async fn get_package_preview(
    app: AppHandle,
    payload: FoundPreviewPayload,
) -> Result<FoundPreviewResult, String> {
    let thumbnails_dir = sims3_thumbnails_dir_for_hint(&app, payload.root_hint.as_deref());
    tauri::async_runtime::spawn_blocking(move || {
        get_package_preview_inner_with_thumbnail_cache(payload, thumbnails_dir.as_deref())
    })
    .await
    .map_err(|e| format!("Preview task failed: {e}"))?
}


fn get_package_preview_inner_with_thumbnail_cache(
    payload: FoundPreviewPayload,
    thumbnails_dir: Option<&Path>,
) -> Result<FoundPreviewResult, String> {
    let item = payload.item;
    let preview_key = item.preview_key.as_deref();
    let thumb_base64 = if item.source_type == "downloads" {
        let sims3pack = read_sims3pack(&item.path).map_err(|e| e.to_string())?;
        let mut best = None;
        for packaged in sims3pack.packaged_files.iter().filter(|pf| pf.length > 0) {
            let payload = read_packaged_payload(&item.path, &sims3pack, packaged)
                .map_err(|e| e.to_string())?;
            let Ok(package) = DBPF::new(&payload) else {
                continue;
            };
            let preview =
                preview_from_package_with_thumbnail_cache(&package, preview_key, thumbnails_dir);
            if preview.is_some() {
                best = preview;
                break;
            }
        }
        best
    } else {
        let bytes = read_dbpf_bytes(&item.container_path)?;
        let package = DBPF::new(&bytes).map_err(|e| format!("Invalid DBPF container: {e:?}"))?;
        preview_from_package_with_thumbnail_cache(&package, preview_key, thumbnails_dir)
    };
    Ok(FoundPreviewResult {
        id: item.id,
        name: item.name,
        path: item.path,
        thumb_base64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_test_dir(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("veiga_packer_{name}_{nonce}"));
        create_dir_all(&path).unwrap();
        path
    }

    fn write_test_package_full(path: &Path, entries: &[(u32, u32, u64, &[u8])]) {
        let mut package = WritablePackage::new(path, false).unwrap();
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .unwrap();
        file.seek(SeekFrom::Start(96)).unwrap();

        for (resource_type, group, instance, data) in entries {
            let chunk_offset = file.stream_position().unwrap() as u32;
            file.write_all(data).unwrap();
            package.entries.push(WritableEntry {
                type_id: *resource_type,
                group: *group,
                id1: (*instance >> 32) as u32,
                id2: *instance as u32,
                instance: *instance,
                chunk_offset,
                file_size: data.len() as u32,
                mem_size: data.len() as u32,
                compressed: 0,
                unknown2: 0,
            });
        }

        package.index_position = file.stream_position().unwrap() as u32;
        drop(file);
        package.write_index_and_header().unwrap();
    }

    fn write_test_package(path: &Path, entries: &[(u32, u64, &[u8])]) {
        let full = entries
            .iter()
            .map(|(resource_type, instance, data)| (*resource_type, 0u32, *instance, *data))
            .collect::<Vec<_>>();
        write_test_package_full(path, &full);
    }

    fn write_test_sims3pack(path: &Path, payloads: &[(&str, Vec<u8>)]) {
        let mut xml = String::from("<Sims3Package>");
        let mut offset = 0u64;
        for (index, (name, payload)) in payloads.iter().enumerate() {
            xml.push_str(&format!(
                "<PackagedFile><Name>{name}</Name><GUID>TEST-{index}</GUID><Length>{}</Length><Offset>{offset}</Offset><ContentType>package</ContentType></PackagedFile>",
                payload.len()
            ));
            offset += payload.len() as u64;
        }
        xml.push_str("</Sims3Package>");

        let mut header = [0u8; 17];
        header[4..11].copy_from_slice(b"TS3Pack");
        header[13..17].copy_from_slice(&(xml.len() as u32).to_le_bytes());

        let mut file = File::create(path).unwrap();
        file.write_all(&header).unwrap();
        file.write_all(xml.as_bytes()).unwrap();
        for (_, payload) in payloads {
            file.write_all(payload).unwrap();
        }
    }

    fn found_for_source(source_type: &str, id: &str, name: &str) -> FoundPackage {
        FoundPackage {
            id: id.to_string(),
            name: name.to_string(),
            path: format!("{source_type}/{name}"),
            container_path: format!("{source_type}/{name}"),
            source_type: source_type.to_string(),
            output_mode: "copy".to_string(),
            output_rel_dir: "Packages".to_string(),
            output_file_name: format!("{name}.package"),
            selected_keys: vec!["0x0333406C-0x00000000-0x0000000000000001".to_string()],
            preview_key: None,
            details: String::new(),
            usage_label: None,
            content_categories: Vec::new(),
            preserve_selected_keys: false,
        }
    }

    fn test_found(name: &str, path: &str, selected_keys: Vec<&str>) -> FoundPackage {
        FoundPackage {
            id: format!("test|{path}"),
            name: name.to_string(),
            path: path.to_string(),
            container_path: path.to_string(),
            source_type: "mods".to_string(),
            output_mode: "copy".to_string(),
            output_rel_dir: "Packages".to_string(),
            output_file_name: Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| path.to_string()),
            selected_keys: selected_keys.into_iter().map(str::to_string).collect(),
            preview_key: None,
            details: String::new(),
            usage_label: None,
            content_categories: Vec::new(),
            preserve_selected_keys: false,
        }
    }

    fn detected_for_source(
        source: &str,
        id: &str,
        name: &str,
        logical_identities: Vec<String>,
    ) -> DetectedCandidate {
        DetectedCandidate {
            found: found_for_source(source, id, name),
            logical_identities,
            content_fingerprint: None,
        }
    }

    fn key_set_fingerprint(keys: &HashSet<String>) -> String {
        let mut sorted = keys.iter().collect::<Vec<_>>();
        sorted.sort_unstable();
        let mut hasher = Sha256::new();
        for key in sorted {
            hasher.update(key.as_bytes());
            hasher.update([0]);
        }
        format!("{:x}", hasher.finalize())
    }

    #[test]
    fn external_thumbnail_cache_matches_instance_and_prefers_expected_cache() {
        let root = temporary_test_dir("external_thumbnail_cache");
        let thumbnails = root.join("Thumbnails");
        create_dir_all(&thumbnails).unwrap();

        let instance = 0x1234_5678_9ABC_DEF0u64;
        let mut cas_png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        cas_png.extend_from_slice(&[1; 32]);
        let mut object_png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        object_png.extend_from_slice(&[2; 64]);

        write_test_package_full(
            &thumbnails.join("CASThumbnails.package"),
            &[(TYPE_THUM_LARGE, 1, instance, cas_png.as_slice())],
        );
        write_test_package_full(
            &thumbnails.join("ObjectThumbnails.package"),
            &[(0xAD366F96, 1, instance, object_png.as_slice())],
        );

        let cas_key = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance,
        };
        let object_key = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance,
        };

        let cas_found = external_thumbnail_base64_from_dir(&thumbnails, cas_key).unwrap();
        let object_found = external_thumbnail_base64_from_dir(&thumbnails, object_key).unwrap();

        assert_eq!(STANDARD.decode(cas_found).unwrap(), cas_png);
        assert_eq!(STANDARD.decode(object_found).unwrap(), object_png);

        let missing = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: instance + 1,
        };
        assert!(external_thumbnail_base64_from_dir(&thumbnails, missing).is_none());

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn library_sim_source_is_copied_beside_packages_tree() {
        let temp = temporary_test_dir("library_sim_source");
        let source = temp.join("Joshua_Bachelor.sim");
        std::fs::write(&source, b"sim-bytes").unwrap();
        let root = temp.join("Output");
        create_dir_all(root.join("Packages")).unwrap();

        copy_library_input_file(&root, source.to_str().unwrap()).unwrap();

        assert_eq!(
            std::fs::read(root.join("SavedSims").join("Joshua_Bachelor.sim")).unwrap(),
            b"sim-bytes"
        );
        assert!(root.join("Packages").is_dir());
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn library_package_source_is_copied_beside_packages_tree() {
        let temp = temporary_test_dir("library_package_source");
        let source = temp.join("Buckstar Bakery.package");
        std::fs::write(&source, b"lot-bytes").unwrap();
        let root = temp.join("Output");
        create_dir_all(root.join("Packages")).unwrap();

        copy_library_input_file(&root, source.to_str().unwrap()).unwrap();

        assert_eq!(
            std::fs::read(root.join("Library").join("Buckstar Bakery.package")).unwrap(),
            b"lot-bytes"
        );
        assert!(root.join("Packages").is_dir());
        std::fs::remove_dir_all(temp).unwrap();
    }


    #[test]
    fn multi_file_sims3pack_uses_each_embedded_manifest_name() {
        let temp = temporary_test_dir("multi_manifest_names");
        let a = temp.join("a.package");
        let b = temp.join("b.package");
        let manifest_a = br#"<Manifest><PackageTitle>Chair A</PackageTitle><LocalizedNames><LocalizedName Language="pt-BR">Cadeira A</LocalizedName></LocalizedNames></Manifest>"#;
        let manifest_b = br#"<Manifest><PackageTitle>Table B</PackageTitle></Manifest>"#;
        let a_inst = 0xAA01u64;
        let b_inst = 0xBB02u64;
        let manifest_kind = ResourceType::XMLManifest.to_u32().unwrap();
        write_test_package(&a, &[(TYPE_OBJD, a_inst, b"object a"), (manifest_kind, 111, manifest_a)]);
        write_test_package(&b, &[(TYPE_OBJD, b_inst, b"object b"), (manifest_kind, 222, manifest_b)]);
        let pack = temp.join("Whole Set.sims3pack");
        write_test_sims3pack(&pack, &[
            ("0x00000000000000001.package", std::fs::read(&a).unwrap()),
            ("0x00000000000000002.package", std::fs::read(&b).unwrap()),
        ]);
        let selected = HashSet::from([
            key_string_from_parts(ResourceKeyParts {resource_type: TYPE_OBJD, resource_group: 0, instance: a_inst}),
            key_string_from_parts(ResourceKeyParts {resource_type: TYPE_OBJD, resource_group: 0, instance: b_inst}),
        ]);
        let mut found = Vec::new();
        scan_downloads_container(&pack, false, &selected, &mut found, None, "pt");
        assert_eq!(found.len(), 2);
        let file_names = found.iter().map(|item| item.found.output_file_name.clone()).collect::<HashSet<_>>();
        assert!(file_names.contains("Cadeira A.package"), "{file_names:?}");
        assert!(file_names.contains("Table B.package"), "{file_names:?}");
        assert!(!file_names.contains("Whole Set.package"));
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn sims3pack_thumbnail_attachment_does_not_count_as_second_dbpf() {
        let temp = temporary_test_dir("sims3pack_with_png");
        let package = temp.join("embedded.package");
        let manifest = b"<Manifest><PackageTitle>Do Not Apply</PackageTitle></Manifest>";
        let manifest_kind = ResourceType::XMLManifest.to_u32().unwrap();
        write_test_package(&package, &[
            (TYPE_OBJD, 0xDEAD, &b"object"[..]),
            (manifest_kind, 10, &manifest[..]),
        ]);
        let sims3pack_path = temp.join("Single CC with Preview.sims3pack");
        write_test_sims3pack(&sims3pack_path, &[
            ("content.package", std::fs::read(&package).unwrap()),
            ("thumbnail.png", vec![0x89, b'P', b'N', b'G', 0, 0, 0, 0]),
        ]);
        let pack = read_sims3pack(&sims3pack_path).unwrap();
        assert_eq!(sims3pack_dbpf_count(&sims3pack_path, &pack), 1);
        let key = key_string_from_parts(ResourceKeyParts {
            resource_type: TYPE_OBJD, resource_group: 0, instance: 0xDEAD
        });
        let mut found = Vec::new();
        scan_downloads_container(&sims3pack_path, false, &HashSet::from([key]), &mut found, None, "en");
        assert_eq!(found.len(), 1);
        assert_ne!(found[0].found.output_file_name, "Do Not Apply.package");
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn single_file_sims3pack_keeps_legacy_naming() {
        let temp = temporary_test_dir("single_unchanged_manifest_names");
        let source = temp.join("embedded.package");
        let manifest = b"<Manifest><PackageTitle>Do Not Apply</PackageTitle></Manifest>";
        let manifest_kind = ResourceType::XMLManifest.to_u32().unwrap();
        write_test_package(&source, &[(TYPE_OBJD, 0x10, b"obj"), (manifest_kind, 2, manifest)]);
        let pack = temp.join("One Package.sims3pack");
        write_test_sims3pack(&pack, &[("embedded.package", std::fs::read(&source).unwrap())]);
        let key = key_string_from_parts(ResourceKeyParts {resource_type: TYPE_OBJD, resource_group: 0, instance: 0x10});
        let mut found = Vec::new();
        scan_downloads_container(&pack, false, &HashSet::from([key]), &mut found, None, "en");
        assert_eq!(found.len(), 1);
        assert_ne!(found[0].found.output_file_name, "Do Not Apply.package");
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn dccache_and_dcbackup_recover_unambiguous_cc_manifest_names() {
        let temp = temporary_test_dir("dccache_dcbackup_manifest_names");
        let manifest = r#"<Manifest><PackageTitle>Desk Original</PackageTitle><LocalizedNames><LocalizedName Language="pt-BR">Mesa de Escritório</LocalizedName></LocalizedNames></Manifest>"#.as_bytes();
        let manifest_kind = ResourceType::XMLManifest.to_u32().unwrap();
        let instance = 0xCAFEu64;
        let key = key_string_from_parts(ResourceKeyParts {resource_type: TYPE_OBJD, resource_group: 0, instance});
        for (source, filename) in [("dccache", "dcdb0.dbc"), ("dcbackup", "random.package")] {
            let path = temp.join(filename);
            write_test_package(&path, &[(TYPE_OBJD, instance, b"desk"), (manifest_kind, 3, manifest)]);
            let mut found = Vec::new();
            scan_package_container(&path, source, "Packages", false, false,
                &HashSet::from([key.clone()]), &mut found, None, "pt");
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].found.output_file_name, "Mesa de Escritório.package");
        }
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn merged_dccache_never_assigns_whole_set_title_to_unrelated_ccs() {
        let temp = temporary_test_dir("dccache_mixed_manifest");
        let file = temp.join("dcdb0.dbc");
        let manifest = b"<Manifest><PackageTitle>Whole Set</PackageTitle></Manifest>";
        let manifest_kind = ResourceType::XMLManifest.to_u32().unwrap();
        write_test_package(&file, &[
            (TYPE_OBJD, 0x111, b"object a"),
            (TYPE_OBJD, 0x222, b"object b"),
            (manifest_kind, 1, manifest)
        ]);
        let keys = HashSet::from([
            key_string_from_parts(ResourceKeyParts {resource_type: TYPE_OBJD, resource_group: 0, instance: 0x111}),
            key_string_from_parts(ResourceKeyParts {resource_type: TYPE_OBJD, resource_group: 0, instance: 0x222}),
        ]);
        let mut found = Vec::new();
        scan_package_container(&file, "dccache", "Packages", true, false, &keys, &mut found, None, "en");
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|item| item.found.output_file_name != "Whole Set.package"));
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn logical_export_file_names_follow_display_names() {
        assert_eq!(
            logical_package_file_name("GalataCounter"),
            "GalataCounter.package"
        );
        assert_eq!(
            logical_package_file_name("SomeObject"),
            "SomeObject.package"
        );
        assert_eq!(
            logical_package_file_name("[Creator] Galata Counter.package"),
            "[Creator] Galata Counter.package"
        );
        assert_eq!(
            safe_manifest_package_file_name("TShirtMickey.package"),
            "TShirtMickey.package"
        );
        assert_eq!(logical_package_file_name("Bad:Name"), "Bad_Name.package");
    }

    #[test]
    fn dcbackup_copy_prefers_reliable_logical_name() {
        let key = format!("0x{TYPE_OBJD:08X}-0x00000000-0x0000000000000001");
        assert_eq!(
            preferred_package_output_file_name(
                Path::new("C:/DCBackup/0x2084dd0cd3339c610332ab8c17d9da9a.package"),
                "GalataCounter",
                &key,
                "copy",
                true,
            ),
            "GalataCounter.package"
        );
    }

    #[test]
    fn copy_mode_uses_logical_name_for_a_logical_item() {
        let key = format!("0x{TYPE_OBJD:08X}-0x00000000-0x0000000000000001");
        assert_eq!(
            preferred_package_output_file_name(
                Path::new("C:/Mods/PhysicalName.package"),
                "LogicalName",
                &key,
                "copy",
                true,
            ),
            "LogicalName.package"
        );
    }

    #[test]
    fn physical_package_precedes_technical_instance_fallback() {
        let key = format!("0x{TYPE_OBJD:08X}-0x00000000-0x0000000000000001");
        let technical = format!("{}-{:016X}", kind_from_type(TYPE_OBJD), 1_u64);
        assert_eq!(
            preferred_package_output_file_name(
                Path::new("C:/DCBackup/PhysicalFallback.package"),
                &technical,
                &key,
                "copy",
                true,
            ),
            "PhysicalFallback.package"
        );
    }

    #[test]
    fn technical_instance_is_last_fallback_for_non_package_container() {
        let key = format!("0x{TYPE_OBJD:08X}-0x00000000-0x0000000000000001");
        let technical = format!("{}-{:016X}", kind_from_type(TYPE_OBJD), 1_u64);
        assert_eq!(
            preferred_package_output_file_name(
                Path::new("C:/DCCache/dcdb0.dbc"),
                &technical,
                &key,
                "clone",
                true,
            ),
            format!("{technical}.package")
        );
    }

    fn tone_data(textures: &[u64]) -> Vec<u8> {
        let mut data = vec![1u8; 12];
        for texture in textures {
            data.extend_from_slice(&texture.to_le_bytes());
            data.extend_from_slice(&[0u8; 4]);
        }
        data
    }

    #[test]
    fn skin_texture_slot_ids_map_to_ea_ages() {
        // KBPrimerSD (Skininator) default replacement: puBody_n.
        assert_eq!(super::known_ea_skin_texture_age(0x19D1_37BA_2DC4_D6CF), Some("infantil"));
        assert_eq!(super::known_ea_skin_texture_age(0x19D1_37BA_2DC4_D6CC), Some("infantil"));
        assert_eq!(super::known_ea_skin_texture_age(0x70D5_AD26_3E9B_01CE), None);
    }

    #[test]
    fn skin_tones_group_title_suffixes_and_bring_their_textures() {
        let path = temporary_test_dir("tone_family").join("tones.package");
        let alien = 0xF518_6921_3ED8_FB95u64;
        let custom0 = 0xB5DD_EB51_9E2F_B3CCu64;
        let custom1 = 0xB5DD_EB51_9E2F_B3CDu64;
        let other = 0x0780_44C8_6D12_F451u64;
        let shared_dds = 0x49ED_DDB5_B12B_A861u64;
        let alien_dds = 0x77C3_AA74_2065_B9C8u64;
        let other_dds = 0x0B34_DB49_C972_77BAu64;
        let mut names = BTreeMap::new();
        names.insert(alien, "GLAM SKIN_Alien".to_string());
        names.insert(custom0, "GLAM SKIN_custom_0".to_string());
        names.insert(custom1, "GLAM SKIN_custom_1".to_string());
        names.insert(other, "PYXIS_custom_1".to_string());
        let key_data = build_key_data_from_names(&names);
        let d_alien = tone_data(&[shared_dds, alien_dds]);
        let d_custom0 = tone_data(&[shared_dds]);
        let d_custom1 = tone_data(&[shared_dds]);
        let d_other = tone_data(&[other_dds]);
        let img_shared = vec![0x44u8; 64];
        let img_alien = vec![0x45u8; 64];
        let img_other = vec![0x46u8; 64];
        write_test_package_full(
            &path,
            &[
                (TYPE_KEY, 0, 0, key_data.as_slice()),
                (TYPE_SKINTONE, 0, alien, d_alien.as_slice()),
                (TYPE_SKINTONE, 0, custom0, d_custom0.as_slice()),
                (TYPE_SKINTONE, 0, custom1, d_custom1.as_slice()),
                (TYPE_SKINTONE, 0, other, d_other.as_slice()),
                (TYPE_IMG, 0, shared_dds, img_shared.as_slice()),
                (TYPE_IMG, 0, alien_dds, img_alien.as_slice()),
                (TYPE_IMG, 0, other_dds, img_other.as_slice()),
            ],
        );
        let mmap = open_package(&path.display().to_string()).unwrap();
        let package = DBPF::new(&mmap).unwrap();
        let name_map = package_resource_names(&package);

        // "GLAM SKIN_Alien" joins "GLAM SKIN": 2 skins, not 3.
        let items = build_skintone_group_items(&package, "", &name_map);
        let labels: Vec<&str> = items.iter().map(|item| item.label.as_str()).collect();
        assert_eq!(labels, vec!["GLAM SKIN", "PYXIS"]);
        assert_eq!(items[0].key.split("||").count(), 3);

        let tone = |instance| ResourceKeyParts {
            resource_type: TYPE_SKINTONE,
            resource_group: 0,
            instance,
        };
        let member_key = |resource_type: u32, resource_group: u32, instance: u64| {
            key_string_from_parts(ResourceKeyParts {
                resource_type,
                resource_group,
                instance,
            })
        };
        let glam: HashSet<String> = tone_group_members(&package, tone(custom0), &name_map)
            .into_iter()
            .map(key_string_from_parts)
            .collect();
        for instance in [alien, custom0, custom1] {
            assert!(glam.contains(&member_key(TYPE_SKINTONE, 0, instance)));
        }
        assert!(glam.contains(&member_key(TYPE_IMG, 0, shared_dds)));
        assert!(glam.contains(&member_key(TYPE_IMG, 0, alien_dds)));
        assert!(!glam.contains(&member_key(TYPE_IMG, 0, other_dds)));

        // Without any names the textures still come from the tone's own data.
        let no_names = BTreeMap::new();
        let pyxis: HashSet<String> = tone_group_members(&package, tone(other), &no_names)
            .into_iter()
            .map(key_string_from_parts)
            .collect();
        assert!(pyxis.contains(&member_key(TYPE_IMG, 0, other_dds)));
        assert!(!pyxis.contains(&member_key(TYPE_IMG, 0, shared_dds)));

        drop(package);
        drop(mmap);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn duplicate_logical_export_names_use_unique_paths() {
        let temp = temporary_test_dir("duplicate_logical_export_names");
        let source_a = temp.join("SourceA.package");
        let source_b = temp.join("SourceB.package");
        std::fs::write(&source_a, b"a").unwrap();
        std::fs::write(&source_b, b"b").unwrap();

        let make_item = |id: &str, path: &Path| FoundPackage {
            id: id.to_string(),
            name: "GalataCounter".to_string(),
            path: path.display().to_string(),
            container_path: path.display().to_string(),
            source_type: "dcbackup".to_string(),
            output_mode: "copy".to_string(),
            output_rel_dir: "Packages".to_string(),
            output_file_name: logical_package_file_name("GalataCounter"),
            selected_keys: vec![format!("0x{TYPE_OBJD:08X}-0x00000000-0x0000000000000001")],
            preview_key: None,
            details: String::new(),
            usage_label: None,
            content_categories: vec!["Decor".to_string()],
            preserve_selected_keys: false,
        };

        let output = temp.join("Output");
        prepare_output_tree(
            &output,
            &[make_item("a", &source_a), make_item("b", &source_b)],
            None,
        )
        .unwrap();

        assert!(output
            .join("Packages")
            .join("GalataCounter.package")
            .exists());
        assert!(output
            .join("Packages")
            .join("GalataCounter (1).package")
            .exists());
        assert_eq!(
            std::fs::read(output.join("Packages").join("GalataCounter.package")).unwrap(),
            b"a"
        );
        assert_eq!(
            std::fs::read(output.join("Packages").join("GalataCounter (1).package")).unwrap(),
            b"b"
        );
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn usage_context_labels_are_readable_and_serialized() {
        let keys = (1..=5)
            .map(|instance| format!("0x{TYPE_OBJD:08X}-0x00000000-0x{instance:016X}"))
            .collect::<Vec<_>>();
        let item = test_found(
            "Shared Save CC",
            "C:/Mods/Shared Save CC.package",
            keys.iter().map(String::as_str).collect(),
        );
        let usage = InputUsageData {
            all_keys: keys.iter().cloned().collect(),
            usage: vec![
                UsageReference {
                    key: keys[0].clone(),
                    context: UsageContext::HouseholdObjects {
                        household_id: 10,
                        household_name: "Familia Silva".to_string(),
                        lot_id: None,
                        lot_name: None,
                    },
                },
                UsageReference {
                    key: keys[1].clone(),
                    context: UsageContext::CommunityLot {
                        lot_id: 20,
                        lot_name: "Central Park".to_string(),
                        world_id: None,
                        world_name: None,
                    },
                },
                UsageReference {
                    key: keys[2].clone(),
                    context: UsageContext::ResidentialLot {
                        lot_id: 30,
                        lot_name: "Goth Manor".to_string(),
                        world_id: None,
                        world_name: None,
                    },
                },
                UsageReference {
                    key: keys[3].clone(),
                    context: UsageContext::World {
                        world_id: Some(40),
                        world_name: "Sunset Valley".to_string(),
                    },
                },
                UsageReference {
                    key: keys[4].clone(),
                    context: UsageContext::Sim {
                        sim_id: 50,
                        sim_name: "Bella Goth".to_string(),
                        household_id: Some(10),
                        household_name: Some("Familia Silva".to_string()),
                        is_npc: false,
                    },
                },
            ],
        };

        let scoped = apply_usage_contexts_to_found_items(vec![item], &usage);
        let labels = scoped
            .iter()
            .filter_map(|item| item.usage_label.clone())
            .collect::<HashSet<_>>();
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].output_rel_dir, "Packages/Shared CC");
        assert_eq!(labels.len(), 1);

        let usage_label = scoped[0].usage_label.as_deref().unwrap_or_default();
        assert!(usage_label.contains("Household Objects: Familia Silva"));
        assert!(usage_label.contains("Community Lot: Central Park"));
        assert!(usage_label.contains("Residential Lot: Goth Manor"));
        assert!(usage_label.contains("World: Sunset Valley"));
        assert!(usage_label.contains("Sim: Bella Goth"));

        let serialized = serde_json::to_value(&scoped[0]).unwrap();
        assert!(serialized
            .get("usageLabel")
            .and_then(|value| value.as_str())
            .is_some());
    }

    fn simo_fixture(keys: &[ResourceKeyParts]) -> Vec<u8> {
        let mut data = Vec::with_capacity(10 + keys.len() * 16);
        data.extend(0x15u32.to_le_bytes());
        data.extend(0u32.to_le_bytes());
        data.extend((keys.len() as u16).to_le_bytes());
        for key in keys {
            data.extend(key.instance.to_le_bytes());
            data.extend(key.resource_group.to_le_bytes());
            data.extend(key.resource_type.to_le_bytes());
        }
        data
    }

    fn simo_fixture_version(version: u32, keys: &[ResourceKeyParts]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend(version.to_le_bytes());
        data.extend(0u32.to_le_bytes());
        if version >= 0x15 {
            data.extend((keys.len() as u16).to_le_bytes());
        } else {
            data.push(keys.len() as u8);
        }
        for key in keys {
            data.extend(key.instance.to_le_bytes());
            data.extend(key.resource_group.to_le_bytes());
            data.extend(key.resource_type.to_le_bytes());
        }
        data
    }

    fn famd_fixture(name: &str) -> Vec<u8> {
        let words = name.encode_utf16().collect::<Vec<_>>();
        let mut data = vec![0; 16];
        data.extend((words.len() as u32).to_le_bytes());
        for word in words {
            data.extend(word.to_le_bytes());
        }
        data
    }

    fn tgi_sime_fixture(parts: &[ResourceKeyParts]) -> Vec<u8> {
        let mut data = Vec::with_capacity(parts.len() * 16);
        for part in parts {
            data.extend(part.instance.to_le_bytes());
            data.extend(part.resource_group.to_le_bytes());
            data.extend(part.resource_type.to_le_bytes());
        }
        data
    }

    fn named_sime_fixture(name: &str, parts: &[ResourceKeyParts]) -> Vec<u8> {
        let name_offset = 16usize;
        let words = name.encode_utf16().collect::<Vec<_>>();
        let mut data = vec![0u8; name_offset];

        data[0..2].copy_from_slice(&4u16.to_le_bytes());
        data[2..4].copy_from_slice(&0u16.to_le_bytes());
        data[4..6].copy_from_slice(&0u16.to_le_bytes());
        data[6..10].copy_from_slice(&(name_offset as u32).to_le_bytes());

        data.extend((words.len() as i32).to_le_bytes());
        for word in words {
            data.extend(word.to_le_bytes());
        }
        for part in parts {
            data.extend(part.instance.to_le_bytes());
            data.extend(part.resource_group.to_le_bytes());
            data.extend(part.resource_type.to_le_bytes());
        }
        data
    }

    fn type_first_tgi_fixture(parts: &[ResourceKeyParts]) -> Vec<u8> {
        let mut data = Vec::with_capacity(parts.len() * 16);
        for part in parts {
            data.extend(part.resource_type.to_le_bytes());
            data.extend(part.resource_group.to_le_bytes());
            data.extend(part.instance.to_le_bytes());
        }
        data
    }

    fn write_minimal_save_folder(path: &Path) {
        create_dir_all(path).unwrap();
        write_test_package(&path.join("World.nhd"), &[(TYPE_REFS, 1, b"")]);
        write_test_package(
            &path.join("WorldExportDB.package"),
            &[(TYPE_SIMO, 1, &simo_fixture(&[]))],
        );
    }

    #[test]
    fn save_game_reader_supports_sims3_and_backup_folders() {
        let temp = temporary_test_dir("save_game_supports");
        let save = temp.join("Sunset Valley.sims3");
        let backup = temp.join("Sunset Valley.sims3.backup");
        write_minimal_save_folder(&save);
        write_minimal_save_folder(&backup);
        assert!(SaveGameReader::supports(&save));
        assert!(SaveGameReader::supports(&backup));
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn save_game_reader_rejects_file_paths_and_non_save_dirs() {
        let temp = temporary_test_dir("save_game_rejects");
        let file_path = temp.join("Sunset Valley.sims3");
        std::fs::write(&file_path, b"not a folder").unwrap();
        let plain_dir = temp.join("PlainFolder");
        create_dir_all(&plain_dir).unwrap();
        assert!(!SaveGameReader::supports(&file_path));
        assert!(!SaveGameReader::supports(&plain_dir));
        assert!(input_match_keys(plain_dir.to_str().unwrap())
            .unwrap_err()
            .contains("save game"));
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn sime_parser_collects_simo_and_skintone_refs() {
        let simo = ResourceKeyParts {
            resource_type: TYPE_SIMO,
            resource_group: 0,
            instance: 0x1111,
        };
        let skin = ResourceKeyParts {
            resource_type: TYPE_SKINTONE,
            resource_group: 0,
            instance: 0x2222,
        };
        let ignored_casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x3333,
        };
        let data = tgi_sime_fixture(&[simo, skin, ignored_casp, simo]);
        let mut simo_refs = HashSet::new();
        let mut direct_keys = HashSet::new();
        collect_sime_save_references(&data, &mut simo_refs, &mut direct_keys);
        assert_eq!(simo_refs, HashSet::from([(0, simo.instance)]));
        assert_eq!(direct_keys, HashSet::from([key_string_from_parts(skin)]));
    }

    #[test]
    fn save_usage_keeps_full_manifest_resource_set_for_scoped_clone() {
        let anchor = "0x319E4F1D-0x00000000-0x0000000000000101".to_string();
        let dependency = "0x00B2D882-0x00000000-0x0000000000000202".to_string();
        let item = FoundPackage {
            id: "manifest-item".to_string(),
            name: "Original Chair".to_string(),
            path: "C:/Mods/Merged.package".to_string(),
            container_path: "C:/Mods/Merged.package".to_string(),
            source_type: "mods".to_string(),
            output_mode: "clone".to_string(),
            output_rel_dir: "Packages".to_string(),
            output_file_name: "Original Chair.package".to_string(),
            selected_keys: vec![anchor.clone(), dependency.clone()],
            preview_key: Some(anchor.clone()),
            details: "Merge Manifest: Original Chair.package".to_string(),
            usage_label: None,
            content_categories: vec!["Comfort".to_string()],
            preserve_selected_keys: true,
        };
        let usage = InputUsageData {
            all_keys: HashSet::from([anchor.clone()]),
            usage: vec![UsageReference {
                key: anchor,
                context: UsageContext::Sim {
                    sim_id: 1,
                    sim_name: "Test Sim".to_string(),
                    household_id: None,
                    household_name: None,
                    is_npc: false,
                },
            }],
        };

        let scoped = apply_usage_contexts_to_found_items(vec![item], &usage);
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].selected_keys.len(), 2);
        assert!(scoped[0].selected_keys.contains(&dependency));
        assert_eq!(scoped[0].output_rel_dir, "Packages/Test Sim");
        assert_eq!(scoped[0].usage_label.as_deref(), Some("Sim: Test Sim"));
    }

    #[test]
    fn save_usage_consolidates_shared_cc_and_keeps_all_sim_usage_labels() {
        let temp = temporary_test_dir("save_usage_two_sims");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();

        let simo_a = ResourceKeyParts {
            resource_type: TYPE_SIMO,
            resource_group: 0,
            instance: 0x101,
        };
        let simo_b = ResourceKeyParts {
            resource_type: TYPE_SIMO,
            resource_group: 0,
            instance: 0x202,
        };
        let shared_hair = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x9999,
        };

        write_test_package(
            &save.join("TravelDB.package"),
            &[
                (TYPE_SIME, 0xAAA1, &tgi_sime_fixture(&[simo_a])),
                (TYPE_SIME, 0xBBB2, &tgi_sime_fixture(&[simo_b])),
            ],
        );
        write_test_package(
            &save.join("SunsetExportDB.package"),
            &[
                (TYPE_SIMO, simo_a.instance, &simo_fixture(&[shared_hair])),
                (TYPE_SIMO, simo_b.instance, &simo_fixture(&[shared_hair])),
            ],
        );
        write_test_package(&save.join("Sunset Valley.nhd"), &[(TYPE_REFS, 1, b"")]);

        let usage = SaveGameReader::usage_data(&save).unwrap();
        let item = test_found(
            "HairShared",
            "C:/Mods/HairShared.package",
            vec![&key_string_from_parts(shared_hair)],
        );
        let scoped = apply_usage_contexts_to_found_items(vec![item], &usage);

        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].output_rel_dir, "Packages/Shared CC");
        let label = scoped[0].usage_label.as_deref().unwrap_or_default();
        assert!(label.contains("Sim: Sim [AAA1]"));
        assert!(label.contains("Sim: Sim [BBB2]"));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn save_usage_places_nhd_objects_under_world_context() {
        let temp = temporary_test_dir("save_usage_world_object");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();
        let world_object = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0x600,
        };

        write_test_package(&save.join("TravelDB.package"), &[(TYPE_SIME, 1, b"")]);
        write_test_package(
            &save.join("SunsetExportDB.package"),
            &[(TYPE_SIMO, 1, &simo_fixture(&[]))],
        );
        write_test_package(
            &save.join("Sunset Valley.nhd"),
            &[(TYPE_REFS, 1, &type_first_tgi_fixture(&[world_object]))],
        );

        let usage = SaveGameReader::usage_data(&save).unwrap();
        let item = test_found(
            "WorldTree",
            "C:/Mods/WorldTree.package",
            vec![&key_string_from_parts(world_object)],
        );
        let scoped = apply_usage_contexts_to_found_items(vec![item], &usage);
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].output_rel_dir, "Packages/Sunset Valley CCs");
        assert!(scoped[0]
            .usage_label
            .as_deref()
            .unwrap_or_default()
            .contains("World: Sunset Valley"));
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn save_game_reader_prefers_sime_referenced_simos_and_reads_all_nhds() {
        let temp = temporary_test_dir("save_game_reader_full");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();

        let referenced_simo = ResourceKeyParts {
            resource_type: TYPE_SIMO,
            resource_group: 0,
            instance: 0x100,
        };
        let skin = ResourceKeyParts {
            resource_type: TYPE_SKINTONE,
            resource_group: 0,
            instance: 0x200,
        };
        let casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x300,
        };
        let face = ResourceKeyParts {
            resource_type: TYPE_FACE,
            resource_group: 0,
            instance: 0x400,
        };
        let stale_casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x500,
        };
        let world_object = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0x600,
        };
        let inventory_object = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0x700,
        };

        write_test_package(
            &save.join("TravelDB.package"),
            &[(TYPE_SIME, 1, &tgi_sime_fixture(&[referenced_simo, skin]))],
        );
        write_test_package(
            &save.join("SunsetExportDB.package"),
            &[
                (
                    TYPE_SIMO,
                    referenced_simo.instance,
                    &simo_fixture(&[casp, face]),
                ),
                (TYPE_SIMO, 0x999, &simo_fixture(&[stale_casp])),
            ],
        );
        write_test_package(
            &save.join("Sunset Valley.nhd"),
            &[(TYPE_REFS, 1, &type_first_tgi_fixture(&[world_object]))],
        );
        write_test_package(
            &save.join("France.nhd"),
            &[(
                TYPE_INV,
                1,
                &type_first_tgi_fixture(&[inventory_object, world_object]),
            )],
        );

        let keys = SaveGameReader::resource_keys(&save).unwrap();
        assert!(keys.contains(&key_string_from_parts(casp)));
        assert!(keys.contains(&key_string_from_parts(face)));
        assert!(keys.contains(&key_string_from_parts(skin)));
        assert!(keys.contains(&key_string_from_parts(world_object)));
        assert!(keys.contains(&key_string_from_parts(inventory_object)));
        assert!(!keys.contains(&key_string_from_parts(stale_casp)));
        assert_eq!(keys.len(), 5);
        std::fs::remove_dir_all(temp).unwrap();
    }


    #[test]
    fn simo_pre_0x15_byte_count_is_read() {
        // Pre-Island-Paradise outfits store the TGI count as a byte. Reading
        // it as a word used to inflate the count with the first instance
        // byte (0xAB here) and the outfit was skipped silently.
        let casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0xAB,
        };
        for version in [0x08, 0x0E, 0x14] {
            let keys = read_simo_resource_keys(&simo_fixture_version(version, &[casp])).unwrap();
            assert_eq!(
                keys,
                HashSet::from([key_string_from_parts(casp)]),
                "version {version:#x}"
            );
        }
        let keys = read_simo_resource_keys(&simo_fixture_version(0x15, &[casp])).unwrap();
        assert_eq!(keys, HashSet::from([key_string_from_parts(casp)]));
    }

    #[test]
    fn simo_legacy_inline_keys_are_scanned() {
        let casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x1234,
        };
        let mut data = 0x07u32.to_le_bytes().to_vec();
        data.extend(type_first_tgi_fixture(&[casp]));
        let keys = read_simo_resource_keys(&data).unwrap();
        assert!(keys.contains(&key_string_from_parts(casp)));
    }

    #[test]
    fn save_rescues_unreferenced_outfits_when_referenced_yield_no_cc() {
        let temp = temporary_test_dir("save_rescue_fallback");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();
        let referenced_simo = ResourceKeyParts {
            resource_type: TYPE_SIMO,
            resource_group: 0,
            instance: 0x100,
        };
        let cc_casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x300,
        };
        write_test_package(
            &save.join("TravelDB.package"),
            &[(TYPE_SIME, 1, &tgi_sime_fixture(&[referenced_simo]))],
        );
        write_test_package(
            &save.join("SunsetExportDB.package"),
            &[
                (TYPE_SIMO, referenced_simo.instance, &simo_fixture(&[])),
                (TYPE_SIMO, 0x999, &simo_fixture(&[cc_casp])),
            ],
        );
        write_test_package(&save.join("Sunset Valley.nhd"), &[(TYPE_REFS, 1, b"")]);

        let keys = SaveGameReader::resource_keys(&save).unwrap();
        assert!(keys.contains(&key_string_from_parts(cc_casp)));
        let usage = SaveGameReader::usage_data(&save).unwrap();
        assert!(usage.all_keys.contains(&key_string_from_parts(cc_casp)));
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn save_rescues_outfits_outside_exportdb() {
        // Cleaned/partial save: no ExportDB at all, outfit lives in TravelDB.
        let temp = temporary_test_dir("save_rescue_traveldb_simo");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();
        let cc_casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x300,
        };
        write_test_package(
            &save.join("TravelDB.package"),
            &[
                (TYPE_SIME, 1, b""),
                (TYPE_SIMO, 0x100, &simo_fixture(&[cc_casp])),
            ],
        );
        write_test_package(&save.join("Sunset Valley.nhd"), &[(TYPE_REFS, 1, b"")]);

        let keys = SaveGameReader::resource_keys(&save).unwrap();
        assert!(keys.contains(&key_string_from_parts(cc_casp)));
        let usage = SaveGameReader::usage_data(&save).unwrap();
        assert!(usage.all_keys.contains(&key_string_from_parts(cc_casp)));
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn save_pattern_and_build_catalog_cc_are_seeds() {
        let temp = temporary_test_dir("save_pattern_build_seeds");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();
        let pattern = ResourceKeyParts {
            resource_type: TYPE_PATTERN,
            resource_group: 0,
            instance: 0x400,
        };
        let wall = ResourceKeyParts {
            resource_type: TYPE_CWAL,
            resource_group: 0,
            instance: 0x500,
        };
        let simo = ResourceKeyParts {
            resource_type: TYPE_SIMO,
            resource_group: 0,
            instance: 0x100,
        };
        write_test_package(
            &save.join("TravelDB.package"),
            &[(TYPE_SIME, 1, &tgi_sime_fixture(&[simo]))],
        );
        write_test_package(
            &save.join("SunsetExportDB.package"),
            &[(TYPE_SIMO, simo.instance, &simo_fixture(&[pattern]))],
        );
        write_test_package(
            &save.join("Sunset Valley.nhd"),
            &[(TYPE_REFS, 1, &type_first_tgi_fixture(&[wall]))],
        );

        let keys = SaveGameReader::resource_keys(&save).unwrap();
        assert!(keys.contains(&key_string_from_parts(pattern)));
        assert!(keys.contains(&key_string_from_parts(wall)));
        std::fs::remove_dir_all(temp).unwrap();
    }

    fn objn_fixture(catalog_ids: &[u64]) -> Vec<u8> {
        // OBJN header: version, unknown, OBJK type, count, then
        // (catalog instance, unknown) pairs for the lot objects.
        let mut data = Vec::new();
        data.extend(0x14u32.to_le_bytes());
        data.extend(1u32.to_le_bytes());
        data.extend(TYPE_OBJK.to_le_bytes());
        data.extend((catalog_ids.len() as u32).to_le_bytes());
        for instance in catalog_ids {
            data.extend(instance.to_le_bytes());
            data.extend(0u32.to_le_bytes());
        }
        data
    }

    fn refs_fixture(parts: &[ResourceKeyParts], wide: bool) -> Vec<u8> {
        // REFS v3: version word, flag byte, count, then TGI entries each
        // followed by a word (flag clear) or dword (flag set), and a
        // trailing zero count.
        let mut data = Vec::new();
        data.extend(3u16.to_le_bytes());
        data.push(u8::from(wide));
        data.extend((parts.len() as u32).to_le_bytes());
        for part in parts {
            data.extend(part.resource_type.to_le_bytes());
            data.extend(part.resource_group.to_le_bytes());
            data.extend(part.instance.to_le_bytes());
            if wide {
                data.extend(0u32.to_le_bytes());
            } else {
                data.extend(0u16.to_le_bytes());
            }
        }
        data.extend(0u32.to_le_bytes());
        data
    }

    fn objs_fixture(parts: &[ResourceKeyParts]) -> Vec<u8> {
        // OBJS header (28 bytes) pointing at a TGI table of standard-order
        // type/group/instance entries.
        let mut data = Vec::new();
        data.extend(0x500u32.to_le_bytes());
        data.extend(b"OBJS");
        data.extend(0u32.to_le_bytes());
        data.extend(0u32.to_le_bytes());
        data.extend(28u32.to_le_bytes());
        data.extend(28u32.to_le_bytes());
        data.extend(28u32.to_le_bytes());
        data.extend((parts.len() as u32).to_le_bytes());
        data.extend(type_first_tgi_fixture(parts));
        data
    }

    #[test]
    fn save_without_sims_collects_lot_object_and_script_references() {
        // Regression profile from a real CAS save: TravelDB present but
        // empty, no ExportDB, no Sim records and no outfits at all, yet
        // the world database references CC. Verified against the same
        // Sims exported to the Library: the world REFS CASP/FACE/SKINTONE
        // set matched the Library outfits 106/107, while the OBJS
        // script-state table named CAS parts none of the Sims wear, so
        // REFS CAS keys seed the save and OBJS CAS keys must not.
        // Lot objects are OBJD keys in REFS (catalog IDs in OBJN).
        let temp = temporary_test_dir("save_no_sims_lot_objects");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();
        let refs_object = ResourceKeyParts {
            resource_type: TYPE_OBJK,
            resource_group: 0,
            instance: 0xC001,
        };
        let wall = ResourceKeyParts {
            resource_type: TYPE_CWAL,
            resource_group: 0,
            instance: 0xC002,
        };
        let refs_casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0xC006,
        };
        let refs_face = ResourceKeyParts {
            resource_type: TYPE_FACE,
            resource_group: 0,
            instance: 0xC007,
        };
        let refs_skin = ResourceKeyParts {
            resource_type: TYPE_SKINTONE,
            resource_group: 0,
            instance: 0xC008,
        };
        let script_casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0xC003,
        };
        let script_object = ResourceKeyParts {
            resource_type: TYPE_OBJK,
            resource_group: 0,
            instance: 0xC004,
        };
        let objd_of = |parts: ResourceKeyParts| {
            key_string_from_parts(ResourceKeyParts {
                resource_type: TYPE_OBJD,
                ..parts
            })
        };

        write_test_package(&save.join("TravelDB.package"), &[(TYPE_REFS, 1, b"")]);
        write_test_package(
            &save.join("Sunset Valley.nhd"),
            &[
                (TYPE_REFS, 1, &refs_fixture(&[refs_object, wall, refs_casp, refs_face, refs_skin], true)),
                (TYPE_OBJN, 2, &objn_fixture(&[0xC005])),
                (
                    TYPE_OBJS,
                    3,
                    &objs_fixture(&[script_casp, script_object]),
                ),
            ],
        );

        let keys = SaveGameReader::resource_keys(&save).unwrap();
        assert!(keys.contains(&objd_of(refs_object)), "{keys:?}");
        assert!(keys.contains(&key_string_from_parts(wall)), "{keys:?}");
        assert!(keys.contains(&key_string_from_parts(refs_casp)), "{keys:?}");
        assert!(keys.contains(&key_string_from_parts(refs_face)), "{keys:?}");
        assert!(keys.contains(&key_string_from_parts(refs_skin)), "{keys:?}");
        assert!(
            keys.contains(&objd_of(ResourceKeyParts {
                resource_type: TYPE_OBJK,
                resource_group: 0,
                instance: 0xC005,
            })),
            "{keys:?}"
        );
        assert!(!keys.contains(&key_string_from_parts(script_casp)), "{keys:?}");
        assert!(keys.contains(&objd_of(script_object)), "{keys:?}");
        assert!(
            !keys.iter().any(|key| key.starts_with("0x02DC343F")),
            "OBJK references must be normalized to OBJD seeds: {keys:?}"
        );

        let usage = SaveGameReader::usage_data(&save).unwrap();
        assert_eq!(usage.all_keys, keys);
        assert!(usage.usage.iter().any(|reference| {
            reference.key == objd_of(refs_object)
                && matches!(reference.context, UsageContext::World { .. })
        }));
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn save_without_refs_cas_falls_back_to_script_cas_keys() {
        // No outfits and no REFS/INV CAS parts: OBJS script-state CAS
        // keys are the last resort so the save is not reported as
        // having no CC at all.
        let temp = temporary_test_dir("save_script_cas_fallback");
        let save = temp.join("CAS.sims3");
        create_dir_all(&save).unwrap();
        let refs_casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0xD001,
        };
        let refs_face = ResourceKeyParts {
            resource_type: TYPE_FACE,
            resource_group: 0,
            instance: 0xD002,
        };
        let script_object = ResourceKeyParts {
            resource_type: TYPE_OBJK,
            resource_group: 0,
            instance: 0xD003,
        };
        write_test_package(&save.join("TravelDB.package"), &[(TYPE_REFS, 1, b"")]);
        write_test_package(
            &save.join("CAS.nhd"),
            &[
                (TYPE_REFS, 1, &refs_fixture(&[script_object], true)),
                (TYPE_OBJS, 3, &objs_fixture(&[refs_casp, refs_face])),
            ],
        );

        let keys = SaveGameReader::resource_keys(&save).unwrap();
        assert!(keys.contains(&key_string_from_parts(refs_casp)), "{keys:?}");
        assert!(keys.contains(&key_string_from_parts(refs_face)), "{keys:?}");
        let usage = SaveGameReader::usage_data(&save).unwrap();
        assert_eq!(usage.all_keys, keys);
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn duplicate_package_rows_merge_into_one_item() {
        // One package matching through several CASP variants with the
        // same display name/category must list once, carrying all keys.
        let make = |key: &str| {
            let mut found = test_found(
                "UnderwearAccessories",
                "C:/Mods/UnderwearAccessories.package",
                vec![key],
            );
            found.id = format!("mods|underwear|clone|{key}");
            found.output_mode = "clone".to_string();
            DetectedCandidate {
                found,
                logical_identities: logical_identities_for_key(key),
                content_fingerprint: None,
            }
        };
        let items = deduplicate_detected_candidates(vec![
            make("0x034AEECB-0x00000000-0x000000000000E001"),
            make("0x034AEECB-0x00000000-0x000000000000E002"),
            make("0x034AEECB-0x00000000-0x000000000000E003"),
        ]);
        assert_eq!(items.len(), 1, "{items:?}");
        assert_eq!(items[0].selected_keys.len(), 3);
    }

    #[test]
    fn save_with_referenced_outfits_ignores_container_cas_keys() {
        // Control-save behavior: a normal save's world reference store
        // lists CAS keys for the whole town. When referenced outfits were
        // read, those must not add extra CC beyond the Sims' outfits.
        let temp = temporary_test_dir("save_container_cas_gated");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();
        let simo = ResourceKeyParts {
            resource_type: TYPE_SIMO,
            resource_group: 0,
            instance: 0x100,
        };
        let outfit_casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0xA001,
        };
        let townie_casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0xA002,
        };
        let lot_object = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0xA003,
        };
        write_test_package(
            &save.join("TravelDB.package"),
            &[(TYPE_SIME, 1, &tgi_sime_fixture(&[simo]))],
        );
        write_test_package(
            &save.join("SunsetExportDB.package"),
            &[(TYPE_SIMO, simo.instance, &simo_fixture(&[outfit_casp]))],
        );
        write_test_package(
            &save.join("Sunset Valley.nhd"),
            &[(
                TYPE_REFS,
                1,
                &refs_fixture(&[townie_casp, lot_object], false),
            )],
        );

        let keys = SaveGameReader::resource_keys(&save).unwrap();
        assert!(keys.contains(&key_string_from_parts(outfit_casp)), "{keys:?}");
        assert!(keys.contains(&key_string_from_parts(lot_object)), "{keys:?}");
        assert!(
            !keys.contains(&key_string_from_parts(townie_casp)),
            "{keys:?}"
        );
        let usage = SaveGameReader::usage_data(&save).unwrap();
        assert_eq!(usage.all_keys, keys);
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn refs_aligned_parse_does_not_invent_shifted_keys() {
        // An instance whose bytes contain a CASP type pattern must not
        // produce a shifted phantom key when the REFS table parses.
        let object = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0x0000_0000_034A_EECB,
        };
        let keys = collect_refs_reference_keys(&refs_fixture(&[object], false));
        assert_eq!(keys, HashSet::from([key_string_from_parts(object)]));
    }

    #[test]
    fn save_collects_remaining_catalog_seed_types() {
        let temp = temporary_test_dir("save_catalog_seeds");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();
        let catalog = [TYPE_CPRX, TYPE_CTTL, TYPE_CWAT, TYPE_CCFP]
            .iter()
            .enumerate()
            .map(|(index, resource_type)| ResourceKeyParts {
                resource_type: *resource_type,
                resource_group: 0,
                instance: 0xD000 + index as u64,
            })
            .collect::<Vec<_>>();
        write_test_package(&save.join("TravelDB.package"), &[(TYPE_REFS, 1, b"")]);
        write_test_package(
            &save.join("Sunset Valley.nhd"),
            &[(TYPE_REFS, 1, &type_first_tgi_fixture(&catalog))],
        );

        let keys = SaveGameReader::resource_keys(&save).unwrap();
        for parts in &catalog {
            assert!(keys.contains(&key_string_from_parts(*parts)), "{keys:?}");
        }
        let usage = SaveGameReader::usage_data(&save).unwrap();
        assert_eq!(usage.all_keys, keys);
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn official_objk_counterpart_removes_translated_objd() {
        // An official lot object is referenced by OBJK and normalized to
        // the OBJD seed; the official filter must still remove it even
        // when only the OBJK entry is present in the game packages.
        let temp = temporary_test_dir("official_objk_counterpart");
        let packages = temp.join("GameData/Shared/Packages");
        create_dir_all(&packages).unwrap();
        write_test_package(
            &packages.join("FullBuild0.package"),
            &[(TYPE_OBJK, 0xE001, b"")],
        );
        let official_keys = collect_official_game_resource_keys(&temp);
        let translated_official = key_string_from_parts(ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0xE001,
        });
        let custom = key_string_from_parts(ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0xE002,
        });
        let mut keys = HashSet::from([translated_official, custom.clone()]);
        assert_eq!(
            remove_keys_present_in_official_set(&mut keys, &official_keys),
            1
        );
        assert_eq!(keys, HashSet::from([custom]));
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn household_reader_translates_objk_object_references() {
        let temp = temporary_test_dir("household_objk");
        let household_path = temp.join("Household.package");
        let casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0xF001,
        };
        let object = ResourceKeyParts {
            resource_type: TYPE_OBJK,
            resource_group: 0,
            instance: 0xF002,
        };
        write_test_package(
            &household_path,
            &[
                (TYPE_SIMO, 1, &simo_fixture(&[casp])),
                (TYPE_INV, 2, &type_first_tgi_fixture(&[object])),
            ],
        );
        let keys = input_match_keys(household_path.to_str().unwrap()).unwrap();
        assert!(keys.contains(&key_string_from_parts(casp)), "{keys:?}");
        assert!(
            keys.contains(&key_string_from_parts(ResourceKeyParts {
                resource_type: TYPE_OBJD,
                ..object
            })),
            "{keys:?}"
        );
        assert!(
            !keys.contains(&key_string_from_parts(object)),
            "{keys:?}"
        );
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn save_empty_error_carries_scan_diagnostics() {
        let temp = temporary_test_dir("save_empty_diagnostics");
        let save = temp.join("Sunset Valley.sims3");
        write_minimal_save_folder(&save);
        let error = SaveGameReader::usage_data(&save).unwrap_err();
        assert!(error.contains("does not contain referenced custom-content keys"));
        assert!(error.contains("Scan details:"));
        assert!(error.contains("1 ExportDB"));
        assert!(error.contains("1 world database(s)"));
        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn save_usage_recovers_sim_and_household_names_without_duplicating_output() {
        let temp = temporary_test_dir("save_usage_real_names");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();

        let sim_id = 0xAAA1u64;
        let household_id = 0x1234u64;
        let simo = ResourceKeyParts {
            resource_type: TYPE_SIMO,
            resource_group: 0,
            instance: 0x101,
        };
        let hair = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x9999,
        };

        write_test_package(
            &save.join("TravelDB.package"),
            &[(TYPE_SIME, sim_id, &named_sime_fixture("Joshua_Bachelor", &[simo]))],
        );
        write_test_package(
            &save.join("SunsetExportDB.package"),
            &[(TYPE_SIMO, simo.instance, &simo_fixture(&[hair]))],
        );

        let mut famd = famd_fixture("Veiga");
        famd.extend(sim_id.to_le_bytes());
        write_test_package(
            &save.join("Sunset Valley.nhd"),
            &[(TYPE_FAMD, household_id, &famd)],
        );

        let usage = SaveGameReader::usage_data(&save).unwrap();
        let item = test_found(
            "Hair",
            "C:/Mods/Hair.package",
            vec![&key_string_from_parts(hair)],
        );
        let scoped = apply_usage_contexts_to_found_items(vec![item], &usage);

        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].output_rel_dir, "Packages/Household Veiga/Joshua Bachelor");
        let label = scoped[0].usage_label.as_deref().unwrap_or_default();
        assert!(label.contains("Household: Veiga"));
        assert!(label.contains("Sim: Joshua Bachelor"));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn save_usage_keeps_one_physical_cc_for_multiple_sim_users() {
        let key = "0x034AEECB-0x00000000-0x0000000000009999".to_string();
        let item = test_found("Body Hair", "C:/Mods/BodyHair.package", vec![&key]);
        let usage = InputUsageData {
            all_keys: HashSet::from([key.clone()]),
            usage: vec![
                UsageReference {
                    key: key.clone(),
                    context: UsageContext::Sim {
                        sim_id: 1,
                        sim_name: "Joshua Bachelor".to_string(),
                        household_id: Some(10),
                        household_name: Some("Bachelor".to_string()),
                        is_npc: false,
                    },
                },
                UsageReference {
                    key,
                    context: UsageContext::Sim {
                        sim_id: 2,
                        sim_name: "Michael Bachelor".to_string(),
                        household_id: Some(10),
                        household_name: Some("Bachelor".to_string()),
                        is_npc: false,
                    },
                },
            ],
        };

        let scoped = apply_usage_contexts_to_found_items(vec![item], &usage);
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].output_rel_dir, "Packages/Shared CC");
        let label = scoped[0].usage_label.as_deref().unwrap_or_default();
        assert!(label.contains("Sim: Joshua Bachelor"));
        assert!(label.contains("Sim: Michael Bachelor"));
    }

    #[test]
    fn save_usage_scopes_inventory_object_to_unambiguous_household() {
        let temp = temporary_test_dir("save_usage_household_inventory");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();

        let sim_id = 0xAAA1u64;
        let household_id = 0x1234u64;
        let simo = ResourceKeyParts {
            resource_type: TYPE_SIMO,
            resource_group: 0,
            instance: 0x101,
        };
        let hair = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x9999,
        };
        let object = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0x7777,
        };

        write_test_package(
            &save.join("TravelDB.package"),
            &[(
                TYPE_SIME,
                sim_id,
                &named_sime_fixture("Joshua_Bachelor", &[simo]),
            )],
        );
        write_test_package(
            &save.join("SunsetExportDB.package"),
            &[(TYPE_SIMO, simo.instance, &simo_fixture(&[hair]))],
        );

        let mut famd = famd_fixture("Veiga");
        famd.extend(sim_id.to_le_bytes());
        write_test_package(
            &save.join("Sunset Valley.nhd"),
            &[
                (TYPE_FAMD, household_id, &famd),
                (TYPE_INV, sim_id, &type_first_tgi_fixture(&[object])),
            ],
        );

        let usage = SaveGameReader::usage_data(&save).unwrap();

        let sim_item = test_found(
            "Hair",
            "C:/Mods/Hair.package",
            vec![&key_string_from_parts(hair)],
        );
        let sim_scoped = apply_usage_contexts_to_found_items(vec![sim_item], &usage);
        assert_eq!(sim_scoped.len(), 1);
        assert_eq!(sim_scoped[0].output_rel_dir, "Packages/Household Veiga/Joshua Bachelor");
        let sim_usage = sim_scoped[0].usage_label.as_deref().unwrap_or_default();
        assert!(sim_usage.contains("Household: Veiga"));
        assert!(sim_usage.contains("Sim: Joshua Bachelor"));
        assert!(!sim_usage.contains("Sim [AAA1]"));

        let object_item = test_found(
            "Chair",
            "C:/Mods/Chair.package",
            vec![&key_string_from_parts(object)],
        );
        let object_scoped = apply_usage_contexts_to_found_items(vec![object_item], &usage);
        assert_eq!(object_scoped.len(), 1);
        assert_eq!(object_scoped[0].output_rel_dir, "Packages/Household Veiga/Household Objects");
        assert!(object_scoped[0]
            .usage_label
            .as_deref()
            .unwrap_or_default()
            .contains("Household Objects: Veiga"));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn save_usage_scopes_inventory_when_inv_instance_matches_famd_id() {
        let temp = temporary_test_dir("save_usage_household_id_inventory");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();

        let household_id = 0x445566u64;
        let object = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0x8888,
        };

        write_test_package(&save.join("TravelDB.package"), &[(TYPE_SIME, 1, b"")]);
        write_test_package(
            &save.join("SunsetExportDB.package"),
            &[(TYPE_SIMO, 1, &simo_fixture(&[]))],
        );
        write_test_package(
            &save.join("Sunset Valley.nhd"),
            &[
                (TYPE_FAMD, household_id, &famd_fixture("Goth")),
                (TYPE_INV, household_id, &type_first_tgi_fixture(&[object])),
            ],
        );

        let usage = SaveGameReader::usage_data(&save).unwrap();
        let item = test_found(
            "Chair",
            "C:/Mods/Chair.package",
            vec![&key_string_from_parts(object)],
        );
        let scoped = apply_usage_contexts_to_found_items(vec![item], &usage);
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].output_rel_dir, "Packages/Household Goth/Household Objects");
        assert!(scoped[0]
            .usage_label
            .as_deref()
            .unwrap_or_default()
            .contains("Household Objects: Goth"));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn splitter_merge_manifest_restores_original_name_and_is_not_exported() {
        let temp = temporary_test_dir("splitter_manifest_restore");
        let merged = temp.join("Merged.package");
        let object = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0xABCD,
        };
        let key = key_string_from_parts(object);
        let manifest_xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<VeigaS3CCMergeManifest version=\"1\" packageCount=\"1\">\n  <Package id=\"1\" name=\"ArtVitalex Original Chair.package\" originalSize=\"123\" resourceCount=\"1\">\n    <Anchor kind=\"OBJD\" instance=\"0x{instance:016X}\" key=\"{key}\" />\n    <Resource key=\"{key}\" />\n  </Package>\n</VeigaS3CCMergeManifest>\n",
            instance = object.instance,
        );

        write_test_package_full(
            &merged,
            &[
                (TYPE_OBJD, object.resource_group, object.instance, b"chair"),
                (
                    crate::merge_manifest::MANIFEST_TYPE,
                    crate::merge_manifest::MANIFEST_GROUP,
                    crate::merge_manifest::MANIFEST_INSTANCE,
                    manifest_xml.as_bytes(),
                ),
            ],
        );

        let mut detected = Vec::new();
        scan_package_container(
            &merged,
            "mods",
            "Packages",
            false,
            false,
            &HashSet::from([key.clone()]),
            &mut detected,
            None,
            "en",
        );
        assert_eq!(detected.len(), 1);
        let item = &detected[0].found;
        assert_eq!(item.name, "ArtVitalex Original Chair");
        assert_eq!(item.output_file_name, "ArtVitalex Original Chair.package");
        assert_eq!(item.output_mode, "clone");
        assert!(item.preserve_selected_keys);
        assert_eq!(item.selected_keys, vec![key.clone()]);
        assert!(item.details.contains("Merge Manifest"));

        let output = temp.join("Output");
        prepare_output_tree(&output, &[item.clone()], None).unwrap();
        let clone_path = output
            .join("Packages")
            .join("ArtVitalex Original Chair.package");
        let clone_bytes = read_dbpf_bytes_copy(&clone_path.display().to_string()).unwrap();
        let clone = DBPF::new(&clone_bytes).unwrap();
        assert!(clone.files.iter().any(|entry| key_string(entry) == key));
        assert!(!clone.files.iter().any(|entry| {
            is_manifest_tgi(entry.resource_type, entry.resource_group, entry.instance)
        }));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn batch_clone_reuses_one_container_without_mixing_selected_ccs() {
        let temp = temporary_test_dir("batch_clone_same_container");
        let merged = temp.join("Merged.package");
        let a = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0xA1,
        };
        let b = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0xB2,
        };
        write_test_package(
            &merged,
            &[
                (TYPE_OBJD, a.instance, b"object-a"),
                (TYPE_OBJD, b.instance, b"object-b"),
            ],
        );

        let make_item = |name: &str, key: String| FoundPackage {
            id: format!("mods|{name}"),
            name: name.to_string(),
            path: merged.display().to_string(),
            container_path: merged.display().to_string(),
            source_type: "mods".to_string(),
            output_mode: "clone".to_string(),
            output_rel_dir: "Packages".to_string(),
            output_file_name: format!("{name}.package"),
            selected_keys: vec![key],
            preview_key: None,
            details: String::new(),
            usage_label: None,
            content_categories: vec!["Other Objects".to_string()],
            preserve_selected_keys: false,
        };

        let items = vec![
            make_item("Object A", key_string_from_parts(a)),
            make_item("Object B", key_string_from_parts(b)),
        ];
        let output = temp.join("Output");
        prepare_output_tree(&output, &items, None).unwrap();

        let a_bytes = read_dbpf_bytes_copy(
            &output
                .join("Packages/Object A.package")
                .display()
                .to_string(),
        )
        .unwrap();
        let b_bytes = read_dbpf_bytes_copy(
            &output
                .join("Packages/Object B.package")
                .display()
                .to_string(),
        )
        .unwrap();
        let a_pkg = DBPF::new(&a_bytes).unwrap();
        let b_pkg = DBPF::new(&b_bytes).unwrap();

        assert!(a_pkg
            .files
            .iter()
            .any(|entry| entry.resource_type == TYPE_OBJD && entry.instance == a.instance));
        assert!(!a_pkg
            .files
            .iter()
            .any(|entry| entry.resource_type == TYPE_OBJD && entry.instance == b.instance));
        assert!(b_pkg
            .files
            .iter()
            .any(|entry| entry.resource_type == TYPE_OBJD && entry.instance == b.instance));
        assert!(!b_pkg
            .files
            .iter()
            .any(|entry| entry.resource_type == TYPE_OBJD && entry.instance == a.instance));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn mods_package_wins_equivalent_downloads_sims3pack_cc() {
        let temp = temporary_test_dir("mods_vs_downloads_sims3pack");
        let mods_package = temp.join("Chair.package");
        let embedded_package = temp.join("EmbeddedChair.package");
        let selected = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0xCAFE,
        };

        write_test_package(
            &mods_package,
            &[(TYPE_OBJD, selected.instance, b"same-chair")],
        );
        write_test_package(
            &embedded_package,
            &[(TYPE_OBJD, selected.instance, b"same-chair")],
        );

        let sims3pack_path = temp.join("ChairSet.sims3pack");
        write_test_sims3pack(
            &sims3pack_path,
            &[("Chair.package", std::fs::read(&embedded_package).unwrap())],
        );

        let selected_key = key_string_from_parts(selected);
        let find_keys = HashSet::from([selected_key]);
        let mut detected = Vec::new();

        scan_package_container(
            &mods_package,
            "mods",
            "Packages",
            false,
            false,
            &find_keys,
            &mut detected,
            None,
            "en",
        );
        scan_downloads_container(&sims3pack_path, false, &find_keys, &mut detected, None, "en");

        assert_eq!(detected.len(), 2);
        let items = deduplicate_detected_candidates(detected);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source_type, "mods");
        assert_eq!(items[0].container_path, mods_package.display().to_string());

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn downloads_sims3pack_exports_only_the_matched_internal_cc() {
        let temp = temporary_test_dir("downloads_sims3pack_selective");
        let internal_a = temp.join("A.package");
        let internal_b = temp.join("B.package");
        let selected = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0x200,
        };
        let unrelated_a = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0x100,
        };
        let unrelated_b = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 0,
            instance: 0x300,
        };

        write_test_package(
            &internal_a,
            &[(TYPE_OBJD, unrelated_a.instance, b"unrelated-a")],
        );
        write_test_package(
            &internal_b,
            &[
                (TYPE_OBJD, selected.instance, b"selected"),
                (TYPE_OBJD, unrelated_b.instance, b"unrelated-b"),
            ],
        );

        let sims3pack_path = temp.join("WorldSet.sims3pack");
        write_test_sims3pack(
            &sims3pack_path,
            &[
                ("A.package", std::fs::read(&internal_a).unwrap()),
                ("B.package", std::fs::read(&internal_b).unwrap()),
            ],
        );

        let selected_key = key_string_from_parts(selected);
        let mut detected = Vec::new();
        scan_downloads_container(
            &sims3pack_path,
            false,
            &HashSet::from([selected_key.clone()]),
            &mut detected,
            None,
            "en",
        );

        let items = deduplicate_detected_candidates(detected);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source_type, "downloads");
        assert_eq!(items[0].output_mode, "clone");
        assert_eq!(items[0].output_rel_dir, "Packages");
        assert!(items[0].output_file_name.ends_with(".package"));
        assert!(!items[0].output_file_name.ends_with(".sims3pack"));
        assert_ne!(items[0].output_file_name, "WorldSet.package");

        let output = temp.join("Output");
        prepare_output_tree(&output, &items, None).unwrap();
        let created = WalkDir::new(output.join("Packages"))
            .into_iter()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .collect::<Vec<_>>();
        assert_eq!(created.len(), 1);

        let clone_bytes = read_dbpf_bytes_copy(&created[0].path().display().to_string()).unwrap();
        let clone = DBPF::new(&clone_bytes).unwrap();
        assert!(clone.files.iter().any(|entry| {
            entry.resource_type == TYPE_OBJD && entry.instance == selected.instance
        }));
        assert!(!clone.files.iter().any(|entry| {
            entry.resource_type == TYPE_OBJD && entry.instance == unrelated_a.instance
        }));
        assert!(!clone.files.iter().any(|entry| {
            entry.resource_type == TYPE_OBJD && entry.instance == unrelated_b.instance
        }));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn household_reader_extracts_simo_and_object_references() {
        let temp = temporary_test_dir("household_reader");
        let household_path = temp.join("Household.package");
        let casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x1111_2222_3333_4444,
        };
        let face = ResourceKeyParts {
            resource_type: TYPE_FACE,
            resource_group: 0,
            instance: 0x5555_6666_7777_8888,
        };
        let ignored_texture = ResourceKeyParts {
            resource_type: TYPE_IMG,
            resource_group: 0,
            instance: 0x9999_AAAA_BBBB_CCCC,
        };
        let object = ResourceKeyParts {
            resource_type: TYPE_OBJD,
            resource_group: 1,
            instance: 0xDDDD_EEEE_FFFF_0001,
        };
        let simo = simo_fixture(&[casp, face, ignored_texture]);
        let mut object_reference = vec![0xAA, 0xBB, 0xCC];
        object_reference.extend(object.resource_type.to_le_bytes());
        object_reference.extend(object.resource_group.to_le_bytes());
        object_reference.extend(object.instance.to_le_bytes());
        write_test_package(
            &household_path,
            &[(TYPE_SIMO, 1, &simo), (0xB4DD716B, 2, &object_reference)],
        );

        let keys = input_match_keys(household_path.to_str().unwrap()).unwrap();
        assert_eq!(
            keys,
            HashSet::from([
                key_string_from_parts(casp),
                key_string_from_parts(face),
                key_string_from_parts(object),
            ])
        );

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn household_package_uses_family_name_for_folder_and_zip() {
        let temp = temporary_test_dir("household_output_name");
        let household_path = temp.join("ebf_0x1234567890abcdef.package");
        let destination = temp.join("Output");
        let simo = simo_fixture(&[ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 1,
        }]);
        let famd = famd_fixture("Veiga");
        write_test_package(
            &household_path,
            &[(TYPE_SIMO, 1, &simo), (TYPE_FAMD, 2, &famd)],
        );

        let input = household_path.to_str().unwrap();
        let destination = destination.to_str().unwrap();
        assert_eq!(output_base_name(input), "Veiga");
        assert_eq!(
            output_folder_path(destination, input),
            Path::new(destination).join("Veiga")
        );
        assert_eq!(
            output_zip_path(destination, input),
            Path::new(destination).join("Veiga.zip")
        );

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn household_output_name_is_safe_and_falls_back_for_non_households() {
        let temp = temporary_test_dir("household_output_fallback");
        let household_path = temp.join("household.package");
        let settings_path = temp.join("settings.package");
        let malformed_path = temp.join("malformed.package");
        let simo = simo_fixture(&[ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 1,
        }]);
        let porter_famd = famd_fixture("NRaas.Porter:Veiga/Test");
        write_test_package(
            &household_path,
            &[(TYPE_SIMO, 1, &simo), (TYPE_FAMD, 2, &porter_famd)],
        );
        write_test_package(&settings_path, &[(TYPE_FAMD, 1, &famd_fixture("Settings"))]);
        write_test_package(
            &malformed_path,
            &[(TYPE_SIMO, 1, &simo), (TYPE_FAMD, 2, &[0; 20])],
        );

        assert_eq!(
            output_base_name(household_path.to_str().unwrap()),
            "Veiga_Test"
        );
        assert_eq!(
            output_base_name(settings_path.to_str().unwrap()),
            "settings"
        );
        assert_eq!(
            output_base_name(malformed_path.to_str().unwrap()),
            "malformed"
        );

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn configured_library_household_uses_family_output_name() {
        let Ok(household_path) = std::env::var("VEIGA_TEST_LIBRARY_PACKAGE") else {
            return;
        };
        assert_eq!(output_base_name(&household_path), "Veiga");
    }

    #[test]
    fn sims3pack_household_detection_excludes_sim_exports() {
        let temp = temporary_test_dir("sims3pack_household_detection");
        let household_path = temp.join("Household.package");
        let sim_path = temp.join("ExportedSim.package");
        let simo = simo_fixture(&[ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 1,
        }]);
        write_test_package(&household_path, &[(TYPE_SIMO, 1, &simo)]);
        write_test_package(&sim_path, &[(TYPE_SIMO, 1, &simo), (TYPE_SIME, 2, b"sim")]);

        let household_bytes = read_dbpf_bytes_copy(household_path.to_str().unwrap()).unwrap();
        let household = DBPF::new(&household_bytes).unwrap();
        let sim_bytes = read_dbpf_bytes_copy(sim_path.to_str().unwrap()).unwrap();
        let sim = DBPF::new(&sim_bytes).unwrap();

        assert!(HouseholdReader::supports_sims3pack(&household));
        assert!(!HouseholdReader::supports_sims3pack(&sim));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn sims3_install_root_normalization_accepts_root_and_executable_path() {
        let temp = temporary_test_dir("sims3_install_root_normalization");
        let packages = temp.join("GameData/Shared/Packages");
        let executable = temp.join("Game/Bin/TS3W.exe");
        create_dir_all(&packages).unwrap();
        create_dir_all(executable.parent().unwrap()).unwrap();
        std::fs::write(&executable, b"").unwrap();

        assert_eq!(
            normalize_sims3_install_root(temp.to_str().unwrap()),
            Some(temp.clone())
        );
        assert_eq!(
            normalize_sims3_install_root(executable.to_str().unwrap()),
            Some(temp.clone())
        );

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn official_game_index_removes_replacement_tgis_only() {
        let temp = temporary_test_dir("official_game_index");
        let packages = temp.join("GameData/Shared/Packages");
        create_dir_all(&packages).unwrap();
        let official_package = packages.join("FullBuild0.package");
        let official = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x1111_2222_3333_4444,
        };
        let custom = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0xAAAA_BBBB_CCCC_DDDD,
        };
        write_test_package(&official_package, &[(TYPE_CASP, official.instance, b"")]);

        let official_keys = collect_official_game_resource_keys(&temp);
        let mut household_keys = HashSet::from([
            key_string_from_parts(official),
            key_string_from_parts(custom),
        ]);
        assert_eq!(
            remove_keys_present_in_official_set(&mut household_keys, &official_keys),
            1
        );
        assert_eq!(
            household_keys,
            HashSet::from([key_string_from_parts(custom)])
        );

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn configured_library_household_contains_export_principal_keys() {
        let (Ok(household_path), Ok(sims3pack_path)) = (
            std::env::var("VEIGA_TEST_LIBRARY_PACKAGE"),
            std::env::var("VEIGA_TEST_HOUSEHOLD_SIMS3PACK"),
        ) else {
            return;
        };

        let household_keys =
            input_match_keys(&household_path).expect("Library household should expose CC keys");
        let export_keys =
            input_match_keys(&sims3pack_path).expect("matching Sims3Pack should expose TGIs");
        let export_principal = export_keys
            .iter()
            .filter(|key| {
                parse_key(key)
                    .map(|parts| {
                        matches!(
                            parts.resource_type,
                            TYPE_CASP | TYPE_FACE | TYPE_SKINTONE | TYPE_OBJD
                        )
                    })
                    .unwrap_or(false)
            })
            .cloned()
            .collect::<HashSet<_>>();
        let missing = export_principal
            .difference(&household_keys)
            .cloned()
            .collect::<Vec<_>>();

        eprintln!(
            "household fixture: household_keys={}, household_hash={}, export_principal={}, shared={}, missing={:?}",
            household_keys.len(),
            key_set_fingerprint(&household_keys),
            export_principal.len(),
            household_keys.intersection(&export_principal).count(),
            missing
        );
        assert!(!household_keys.is_empty());
        assert!(!export_principal.is_empty());
        assert!(missing.is_empty(), "household missed export principal TGIs");
    }

    #[test]
    fn configured_library_household_audits_mod_matches() {
        let (Ok(household_path), Ok(mods_path)) = (
            std::env::var("VEIGA_TEST_LIBRARY_PACKAGE"),
            std::env::var("VEIGA_TEST_HOUSEHOLD_MODS"),
        ) else {
            return;
        };

        let find_keys = input_match_keys(&household_path).unwrap();
        let mut candidates = Vec::new();
        for entry in WalkDir::new(&mods_path)
            .into_iter()
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry.path().is_file()
                    && matches!(
                        path_extension_lower(entry.path()).as_deref(),
                        Some("package")
                    )
            })
        {
            let relative_dir = mods_output_relative_dir(Path::new(&mods_path), entry.path());
            scan_package_container(
                entry.path(),
                "mods",
                &relative_dir,
                false,
                false,
                &find_keys,
                &mut candidates,
                None,
                "en",
            );
        }

        let items = deduplicate_detected_candidates(candidates);
        let paths = items
            .iter()
            .map(|item| item.path.to_ascii_lowercase())
            .collect::<Vec<_>>();
        for forbidden in [
            "ultimatecascatalogoverhaul",
            "ambodynude_default+penis",
            "buhudain.package",
            "unlocked stencils",
            "lnmuscleslidernudefix",
        ] {
            assert!(
                paths.iter().all(|path| !path.contains(forbidden)),
                "replacement package remained in household results: {forbidden}"
            );
        }
        eprintln!("HOUSEHOLD_MOD_MATCHES={}", items.len());
        for item in items {
            eprintln!(
                "HOUSEHOLD_MOD_MATCH|{}|{}|{}",
                item.path,
                item.name,
                item.selected_keys.join(",")
            );
        }
    }

    #[test]
    fn configured_household_inputs_compare_mod_matches() {
        let (Ok(household_path), Ok(sims3pack_path), Ok(mods_path)) = (
            std::env::var("VEIGA_TEST_LIBRARY_PACKAGE"),
            std::env::var("VEIGA_TEST_HOUSEHOLD_SIMS3PACK"),
            std::env::var("VEIGA_TEST_HOUSEHOLD_MODS"),
        ) else {
            return;
        };

        let scan = |input_path: &str| {
            let find_keys = input_match_keys(input_path).unwrap();
            let mut candidates = Vec::new();
            for entry in WalkDir::new(&mods_path)
                .into_iter()
                .filter_map(|entry| entry.ok())
                .filter(|entry| {
                    entry.path().is_file()
                        && matches!(
                            path_extension_lower(entry.path()).as_deref(),
                            Some("package")
                        )
                })
            {
                let relative_dir = mods_output_relative_dir(Path::new(&mods_path), entry.path());
                scan_package_container(
                    entry.path(),
                    "mods",
                    &relative_dir,
                    false,
                    false,
                    &find_keys,
                    &mut candidates,
                    None,
                    "en",
                );
            }
            deduplicate_detected_candidates(candidates)
        };

        let household_items = scan(&household_path);
        let sims3pack_items = scan(&sims3pack_path);

        let household_keys = input_match_keys(&household_path).unwrap();
        let sims3pack_keys = input_match_keys(&sims3pack_path).unwrap();
        assert_eq!(
            household_keys, sims3pack_keys,
            "matching Library and Sims3Pack household inputs exposed different keys"
        );

        let household_by_path = household_items
            .iter()
            .map(|item| (item.path.to_ascii_lowercase(), item))
            .collect::<HashMap<_, _>>();
        let sims3pack_by_path = sims3pack_items
            .iter()
            .map(|item| (item.path.to_ascii_lowercase(), item))
            .collect::<HashMap<_, _>>();
        assert_eq!(
            household_by_path.keys().collect::<HashSet<_>>(),
            sims3pack_by_path.keys().collect::<HashSet<_>>(),
            "matching Library and Sims3Pack household inputs matched different Mods packages"
        );

        eprintln!(
            "HOUSEHOLD_COMPARE|package={}|sims3pack={}",
            household_items.len(),
            sims3pack_items.len()
        );
        for (path, item) in &household_by_path {
            if !sims3pack_by_path.contains_key(path) {
                eprintln!(
                    "HOUSEHOLD_ONLY|{}|{}",
                    item.path,
                    item.selected_keys.join(",")
                );
            }
        }
        for (path, item) in &sims3pack_by_path {
            if !household_by_path.contains_key(path) {
                eprintln!(
                    "SIMS3PACK_ONLY|{}|{}",
                    item.path,
                    item.selected_keys.join(",")
                );
            }
        }
    }

    #[test]
    fn configured_real_sim_and_sims3pack_share_content_keys() {
        let (Ok(sim_path), Ok(sims3pack_path)) = (
            std::env::var("VEIGA_TEST_SIM"),
            std::env::var("VEIGA_TEST_SIMS3PACK"),
        ) else {
            return;
        };

        let sim_keys = input_match_keys(&sim_path).expect("real .sim should expose ResourceKeys");
        let sims3pack_keys =
            input_match_keys(&sims3pack_path).expect("matching Sims3Pack should expose TGIs");
        let shared = sim_keys.intersection(&sims3pack_keys).count();
        let matchable_sim_keys = sim_keys
            .iter()
            .filter(|key| {
                parse_key(key)
                    .map(|parts| {
                        matches!(
                            parts.resource_type,
                            TYPE_CASP | TYPE_FACE | TYPE_SKINTONE | TYPE_OBJD | TYPE_XML
                        )
                    })
                    .unwrap_or(false)
            })
            .count();

        eprintln!(
            "field fixture: sim_keys={}, matchable_sim_keys={}, sim_hash={}, sims3pack_keys={}, sims3pack_hash={}, shared={}",
            sim_keys.len(),
            matchable_sim_keys,
            key_set_fingerprint(&sim_keys),
            sims3pack_keys.len(),
            key_set_fingerprint(&sims3pack_keys),
            shared
        );
        assert!(!sim_keys.is_empty());
        assert!(!sims3pack_keys.is_empty());
        assert!(
            shared > 0,
            "the matching .sim and Sims3Pack share no content TGIs"
        );

        if let Ok(package_path) = std::env::var("VEIGA_TEST_PACKAGE") {
            let package_keys =
                input_match_keys(&package_path).expect("real .package should expose TGIs");
            eprintln!(
                "package fixture: keys={}, hash={}",
                package_keys.len(),
                key_set_fingerprint(&package_keys)
            );
            assert!(!package_keys.is_empty());
        }
    }

    #[test]
    fn configured_no_manifest_sim_matches_sims3pack_principal_keys() {
        let (Ok(sim_path), Ok(sims3pack_path)) = (
            std::env::var("VEIGA_TEST_SIM_NO_MANIFEST"),
            std::env::var("VEIGA_TEST_SIM_NO_MANIFEST_SIMS3PACK"),
        ) else {
            return;
        };

        let sim_keys = input_match_keys(&sim_path)
            .expect("the no-manifest .sim should expose keys through SIMO");
        let sims3pack_keys =
            input_match_keys(&sims3pack_path).expect("the matching Sims3Pack should expose TGIs");
        let sims3pack_principal = sims3pack_keys
            .iter()
            .filter(|key| {
                parse_key(key)
                    .map(|parts| {
                        matches!(parts.resource_type, TYPE_CASP | TYPE_FACE | TYPE_SKINTONE)
                    })
                    .unwrap_or(false)
            })
            .cloned()
            .collect::<HashSet<_>>();
        let shared = sim_keys.intersection(&sims3pack_principal).count();

        if let Ok(game_root) = std::env::var("VEIGA_TEST_GAME_ROOT") {
            let official_keys = collect_official_game_resource_keys(Path::new(&game_root));
            assert_eq!(
                sim_keys.intersection(&official_keys).count(),
                0,
                "the SIMO fallback retained official replacement TGIs"
            );
        }

        eprintln!(
            "no-manifest fixture: sim_keys={}, sim_hash={}, sims3pack_principal={}, shared={}",
            sim_keys.len(),
            key_set_fingerprint(&sim_keys),
            sims3pack_principal.len(),
            shared
        );
        assert!(!sim_keys.is_empty());
        assert!(!sims3pack_principal.is_empty());
        assert_eq!(sim_keys.len(), 4);
        assert_eq!(
            key_set_fingerprint(&sim_keys),
            "82210fca55f688a90f1d59c27d91fecc8ffb6aad86dc04a6332d5a3218c0864c"
        );
        assert_eq!(
            sim_keys, sims3pack_principal,
            "the .sim fallback and matching Sims3Pack principal TGIs differ"
        );

        if let Ok(mods_path) = std::env::var("VEIGA_TEST_SIM_NO_MANIFEST_MODS") {
            let mut candidates = Vec::new();
            for entry in WalkDir::new(&mods_path)
                .into_iter()
                .filter_map(|entry| entry.ok())
                .filter(|entry| {
                    entry.path().is_file()
                        && matches!(
                            path_extension_lower(entry.path()).as_deref(),
                            Some("package")
                        )
                })
            {
                let relative_dir = mods_output_relative_dir(Path::new(&mods_path), entry.path());
                scan_package_container(
                    entry.path(),
                    "mods",
                    &relative_dir,
                    false,
                    false,
                    &sim_keys,
                    &mut candidates,
                    None,
                    "en",
                );
            }
            let items = deduplicate_detected_candidates(candidates);
            for item in &items {
                let path = item.path.to_ascii_lowercase();
                for forbidden in [
                    "ultimatecascatalogoverhaul",
                    "ambodynude_default+penis",
                    "buhudain.package",
                    "unlocked stencils",
                    "lnmuscleslidernudefix",
                ] {
                    assert!(
                        !path.contains(forbidden),
                        "replacement package remained in .sim results: {forbidden}"
                    );
                }
                eprintln!("NO_MANIFEST_MOD_MATCH|{}|{}", item.path, item.name);
            }
            eprintln!("NO_MANIFEST_MOD_MATCHES={}", items.len());
        }
    }

    #[test]
    fn sim_reader_reads_only_owned_matchable_keys_from_dbpf() {
        let temp = temporary_test_dir("sim_reader");
        let sim_path = temp.join("Fixture.sim");
        let manifest = br#"
            <manifest version="3" packagetype="sim">
              <packageid>0xBBBB</packageid>
              <dependencylist>
                <packageid>0xAAAA</packageid>
                <packageid>0xBBBB</packageid>
              </dependencylist>
              <keylist>
                <reskey>0:034aeecb:00000000:1111111111111111</reskey>
                <reskey>1:034aeecb:00000000:2222222222222222</reskey>
                <reskey>1:00b2d882:00000000:3333333333333333</reskey>
                <reskey>1:0333406c:00000000:4444444444444444</reskey>
              </keylist>
            </manifest>
        "#;
        write_test_package(
            &sim_path,
            &[(ResourceType::XMLManifest.to_u32().unwrap(), 1, manifest)],
        );

        let keys = SimReader::resource_keys(&sim_path).unwrap();
        assert_eq!(
            keys,
            HashSet::from([
                "0x034AEECB-0x00000000-0x2222222222222222".to_string(),
                "0x0333406C-0x00000000-0x4444444444444444".to_string(),
            ])
        );

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn sim_reader_falls_back_to_simo_only_with_sime_marker() {
        let temp = temporary_test_dir("sim_reader_simo_fallback");
        let sim_path = temp.join("Legacy.sim");
        let invalid_path = temp.join("NotASim.sim");
        let casp = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x1111_2222_3333_4444,
        };
        let face = ResourceKeyParts {
            resource_type: TYPE_FACE,
            resource_group: 0,
            instance: 0x5555_6666_7777_8888,
        };
        let ignored_texture = ResourceKeyParts {
            resource_type: TYPE_IMG,
            resource_group: 0,
            instance: 0x9999_AAAA_BBBB_CCCC,
        };
        let simo = simo_fixture(&[casp, face, ignored_texture]);
        write_test_package(&sim_path, &[(TYPE_SIMO, 1, &simo), (TYPE_SIME, 2, b"sim")]);
        write_test_package(&invalid_path, &[(TYPE_SIMO, 1, &simo)]);

        let keys = SimReader::resource_keys(&sim_path).unwrap();
        assert_eq!(
            keys,
            HashSet::from([key_string_from_parts(casp), key_string_from_parts(face)])
        );
        assert!(SimReader::resource_keys(&invalid_path)
            .unwrap_err()
            .contains("SIME"));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn parses_saved_sim_manifest_reskeys_with_dependency_index() {
        let manifest = r#"
            <manifest version="3" packagetype="sim">
              <keylist>
                <reskey>1:034aeecb:00000000:6459a3ec40b2d756</reskey>
                <reskey>2:0358b08a:00000000:f25d8f4b01753aaa</reskey>
              </keylist>
            </manifest>
        "#;

        let keys = collect_sim_manifest_keys(manifest);
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].dependency_index, 1);
        assert_eq!(keys[0].key, "0x034AEECB-0x00000000-0x6459A3EC40B2D756");
        assert_eq!(keys[1].dependency_index, 2);
        assert_eq!(keys[1].key, "0x0358B08A-0x00000000-0xF25D8F4B01753AAA");
    }

    #[test]
    fn rejects_malformed_saved_sim_reskey() {
        assert!(parse_sim_reskey("not-a-resource-key").is_none());
        assert!(parse_sim_reskey("0:034aeecb:00000000:6459a3ec40b2d756:extra").is_none());
    }

    #[test]
    fn saved_sim_uses_only_the_dependency_group_matching_its_own_packageid() {
        let manifest = r#"
            <manifest version="3" packagetype="sim">
              <packageid>0xBBBB</packageid>
              <dependencylist>
                <packageid>0xAAAA</packageid>
                <packageid>0xBBBB</packageid>
                <packageid>0xCCCC</packageid>
              </dependencylist>
              <keylist>
                <reskey>0:034aeecb:00000000:1111111111111111</reskey>
                <reskey>1:034aeecb:00000000:2222222222222222</reskey>
                <reskey>1:00b2d882:00000000:3333333333333333</reskey>
                <reskey>1:0333406c:00000000:5555555555555555</reskey>
                <reskey>2:0358b08a:00000000:4444444444444444</reskey>
              </keylist>
            </manifest>
        "#;

        let keys = collect_sim_owned_dependency_keys(manifest).unwrap();
        assert_eq!(keys.len(), 2);
        assert!(keys.contains("0x034AEECB-0x00000000-0x2222222222222222"));
        assert!(keys.contains("0x0333406C-0x00000000-0x5555555555555555"));
        assert!(!keys.contains("0x00B2D882-0x00000000-0x3333333333333333"));
        assert!(!keys.contains("0x034AEECB-0x00000000-0x1111111111111111"));
        assert!(!keys.contains("0x0358B08A-0x00000000-0x4444444444444444"));
    }

    #[test]
    fn saved_sim_ignores_null_resource_key() {
        let manifest = r#"
            <manifest version="3" packagetype="sim">
              <packageid>0xBBBB</packageid>
              <dependencylist><packageid>0xBBBB</packageid></dependencylist>
              <keylist>
                <reskey>0:00000000:00000000:0000000000000000</reskey>
                <reskey>0:0358b08a:00000000:1111111111111111</reskey>
              </keylist>
            </manifest>
        "#;

        let keys = collect_sim_owned_dependency_keys(manifest).unwrap();
        assert_eq!(keys.len(), 1);
        assert!(!keys.contains("0x00000000-0x00000000-0x0000000000000000"));
        assert!(keys.contains("0x0358B08A-0x00000000-0x1111111111111111"));
    }

    #[test]
    fn saved_sim_prefers_split_packages_over_redundant_merged_aggregate() {
        let key_a = "0x0358B08A-0x00000000-0x0000000000000001";
        let key_b = "0x0358B08A-0x00000000-0x0000000000000002";
        let unrelated = "0x0358B08A-0x00000000-0x0000000000000999";

        let filtered = suppress_saved_sim_merged_candidates(vec![
            SavedSimCandidate {
                found: test_found("CalfSize", "CalfSize.package", vec![key_a]),
                all_keys: HashSet::from([key_a.to_string()]),
                matched_keys: HashSet::from([key_a.to_string()]),
            },
            SavedSimCandidate {
                found: test_found("HeadSize", "HeadSize.package", vec![key_b]),
                all_keys: HashSet::from([key_b.to_string()]),
                matched_keys: HashSet::from([key_b.to_string()]),
            },
            SavedSimCandidate {
                found: test_found("Sliders_Body", "Sliders_Body.package", vec![key_a, key_b]),
                all_keys: HashSet::from([
                    key_a.to_string(),
                    key_b.to_string(),
                    unrelated.to_string(),
                ]),
                matched_keys: HashSet::from([key_a.to_string(), key_b.to_string()]),
            },
        ]);

        let names = filtered
            .into_iter()
            .map(|candidate| candidate.found.name)
            .collect::<HashSet<_>>();
        assert_eq!(
            names,
            HashSet::from(["CalfSize".to_string(), "HeadSize".to_string()])
        );
    }

    #[test]
    fn result_display_name_uses_physical_file_stem() {
        assert_eq!(
            result_display_name(Path::new("Downloads/Creator Item.sims3pack")),
            "Creator Item"
        );
        assert_eq!(
            result_display_name(Path::new("Packages/My Hair.package")),
            "My Hair"
        );
    }

    #[test]
    fn installed_sources_use_splitter_logical_name_in_results() {
        let temp = temporary_test_dir("installed_logical_name");
        let source = temp.join("0x123456789.package");
        write_test_package(&source, &[(TYPE_OBJD, 1, b"")]);
        let bytes = read_dbpf_bytes_copy(&source.to_string_lossy()).unwrap();
        let package = DBPF::new(&bytes).unwrap();
        let key = format!("0x{TYPE_OBJD:08X}-0x00000000-0x0000000000000001");
        let logical_name = selection_output_stem(&package, &key);

        assert_eq!(
            source_result_display_name("dcbackup", &source, &package, &key),
            logical_name
        );
        assert_eq!(
            source_result_display_name("dccache", &source, &package, &key),
            logical_name
        );
        assert_eq!(
            source_result_display_name("mods", &source, &package, &key),
            "0x123456789"
        );

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn dedupe_uses_required_source_priority() {
        let identity = logical_identity("0x034AEECB-0x00000000-0x1111111111111111").unwrap();
        let candidates = vec![
            detected_for_source("dccache", "dccache", "Hair", vec![identity.clone()]),
            detected_for_source("dcbackup", "dcbackup", "Hair", vec![identity.clone()]),
            detected_for_source("downloads", "downloads", "Hair", vec![identity.clone()]),
            detected_for_source("mods", "mods", "Hair", vec![identity]),
        ];
        assert_eq!(candidates.len(), 4);

        let items = deduplicate_detected_candidates(candidates);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source_type, "mods");
    }

    #[test]
    fn mods_wins_when_installed_compound_group_has_extra_identifiers() {
        let shared = "0x034AEECB-0x00000000-0x1111111111111111";
        let mods_only = "0x034AEECB-0x00000000-0x2222222222222222";
        let installed_only = "0x034AEECB-0x00000000-0x3333333333333333";
        let mods_identities = logical_identities_for_key(&format!("{shared}||{mods_only}"));
        let installed_identities =
            logical_identities_for_key(&format!("{shared}||{installed_only}"));
        assert_eq!(mods_identities.len(), 2);
        assert_eq!(installed_identities.len(), 2);

        let candidates = vec![
            detected_for_source(
                "dcbackup",
                "backup",
                "Installed copy",
                installed_identities.clone(),
            ),
            detected_for_source("dccache", "cache", "Cached copy", installed_identities),
            detected_for_source("mods", "mods", "Mods copy", mods_identities),
        ];

        let items = deduplicate_detected_candidates(candidates);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source_type, "mods");
        assert_eq!(items[0].id, "mods");
    }

    #[test]
    fn same_identifying_tgi_dedupes_even_when_dependencies_differ() {
        let main_tgi = "0x034AEECB-0x00000000-0x1111111111111111";
        let identity = logical_identity(main_tgi).unwrap();
        let candidates = vec![
            detected_for_source(
                "dccache",
                "dccache-copy",
                "Hair with dependency B",
                vec![identity.clone()],
            ),
            detected_for_source(
                "mods",
                "mods-copy",
                "Hair with dependency A",
                vec![identity],
            ),
        ];

        let items = deduplicate_detected_candidates(candidates);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source_type, "mods");
    }

    #[test]
    fn shared_dependency_does_not_dedupe_distinct_identifying_tgis() {
        let main_a = "0x034AEECB-0x00000000-0x1111111111111111";
        let main_b = "0x034AEECB-0x00000000-0x2222222222222222";
        let shared_dependency = "0x00B2D882-0x00000000-0xAAAAAAAAAAAAAAAA";
        let identity_a = logical_identity(main_a).unwrap();
        let identity_b = logical_identity(main_b).unwrap();
        assert_ne!(identity_a, identity_b);
        assert!(!identity_a.contains(shared_dependency));
        assert!(!identity_b.contains(shared_dependency));

        let candidates = vec![
            detected_for_source("mods", "cc-a", "Hair A", vec![identity_a]),
            detected_for_source("mods", "cc-b", "Hair B", vec![identity_b]),
        ];

        let items = deduplicate_detected_candidates(candidates);
        assert_eq!(items.len(), 2);
        assert_eq!(
            items
                .into_iter()
                .map(|item| item.id)
                .collect::<HashSet<_>>(),
            HashSet::from(["cc-a".to_string(), "cc-b".to_string()])
        );
    }

    #[test]
    fn auxiliary_resource_matches_are_never_used_to_remove_candidates() {
        for resource_type in [TYPE_XML, TYPE_VPXY, TYPE_GEOM, TYPE_IMG] {
            let key = format!("0x{resource_type:08X}-0x00000000-0xAAAAAAAAAAAAAAAA");
            assert_eq!(logical_identity(&key), None);
        }

        let candidates = vec![
            detected_for_source("mods", "xml-mods", "XML Package A", Vec::new()),
            detected_for_source("dcbackup", "xml-backup", "XML Package B", Vec::new()),
        ];

        let items = deduplicate_detected_candidates(candidates);
        assert_eq!(items.len(), 2);
        assert_eq!(
            items
                .into_iter()
                .map(|item| item.id)
                .collect::<HashSet<_>>(),
            HashSet::from(["xml-mods".to_string(), "xml-backup".to_string()])
        );
    }

    #[test]
    fn identical_installed_package_content_is_hidden_when_mods_has_it() {
        let temp = temporary_test_dir("mods_content_priority");
        let mods = temp.join("Visible Name.package");
        let backup = temp.join("0x123.package");
        let cache = temp.join("dcdb0.dbc");
        let resources = [(TYPE_XML, 1, b"<same-content />".as_slice())];
        write_test_package(&mods, &resources);
        write_test_package(&backup, &resources);
        write_test_package(&cache, &resources);
        let selected_key = format!("0x{TYPE_XML:08X}-0x00000000-0x0000000000000001");
        let find_keys = HashSet::from([selected_key]);
        let mut candidates = Vec::new();

        scan_package_container(
            &mods,
            "mods",
            "Packages",
            false,
            false,
            &find_keys,
            &mut candidates,
            None,
            "en",
        );
        scan_package_container(
            &backup,
            "dcbackup",
            "Packages/Packages (DCBackup)",
            false,
            false,
            &find_keys,
            &mut candidates,
            None,
            "en",
        );
        scan_package_container(
            &cache,
            "dccache",
            "Packages/Packages (DCCache)",
            true,
            false,
            &find_keys,
            &mut candidates,
            None,
            "en",
        );
        assert_eq!(candidates.len(), 3);

        let items = deduplicate_detected_candidates(candidates);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source_type, "mods");
        assert_eq!(items[0].name, "Visible Name");

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn same_auxiliary_tgi_with_different_content_remains_separate() {
        let temp = temporary_test_dir("different_content");
        let mods = temp.join("Mods XML.package");
        let backup = temp.join("Backup XML.package");
        write_test_package(&mods, &[(TYPE_XML, 1, b"<mods />")]);
        write_test_package(&backup, &[(TYPE_XML, 1, b"<backup />")]);
        let selected_key = format!("0x{TYPE_XML:08X}-0x00000000-0x0000000000000001");
        let find_keys = HashSet::from([selected_key]);
        let mut candidates = Vec::new();

        for (path, source) in [(&mods, "mods"), (&backup, "dcbackup")] {
            scan_package_container(
                path,
                source,
                "Packages",
                false,
                false,
                &find_keys,
                &mut candidates,
                None,
                "en",
            );
        }

        let items = deduplicate_detected_candidates(candidates);
        assert_eq!(items.len(), 2);
        assert_eq!(
            items
                .into_iter()
                .map(|item| item.name)
                .collect::<HashSet<_>>(),
            HashSet::from(["Mods XML".to_string(), "XML 0000000000000001".to_string(),])
        );

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn dcbackup_fingerprint_wins_identical_dccache_without_mods() {
        let temp = temporary_test_dir("dcbackup_content_priority");
        let backup = temp.join("0x123.package");
        let cache = temp.join("dcdb0.dbc");
        let resources = [(TYPE_XML, 1, b"<same-installed-content />".as_slice())];
        write_test_package(&backup, &resources);
        write_test_package(&cache, &resources);
        let selected_key = format!("0x{TYPE_XML:08X}-0x00000000-0x0000000000000001");
        let find_keys = HashSet::from([selected_key]);
        let mut candidates = Vec::new();

        scan_package_container(
            &cache,
            "dccache",
            "Packages/Packages (DCCache)",
            true,
            false,
            &find_keys,
            &mut candidates,
            None,
            "en",
        );
        scan_package_container(
            &backup,
            "dcbackup",
            "Packages/Packages (DCBackup)",
            false,
            false,
            &find_keys,
            &mut candidates,
            None,
            "en",
        );

        let items = deduplicate_detected_candidates(candidates);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source_type, "dcbackup");

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn downloads_wins_when_mods_is_absent() {
        let identity = logical_identity("0x034AEECB-0x00000000-0x1111111111111111").unwrap();
        let candidates = ["dccache", "dcbackup", "downloads"]
            .into_iter()
            .map(|source| detected_for_source(source, source, "Hair", vec![identity.clone()]))
            .collect();

        let items = deduplicate_detected_candidates(candidates);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source_type, "downloads");
    }

    #[test]
    fn dcbackup_wins_dccache_when_downloads_is_not_present() {
        let identity = logical_identity("0x034AEECB-0x00000000-0x1111111111111111").unwrap();
        let candidates = vec![
            detected_for_source("dccache", "dccache", "Hair", vec![identity.clone()]),
            detected_for_source("dcbackup", "dcbackup", "Hair", vec![identity]),
        ];

        let items = deduplicate_detected_candidates(candidates);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source_type, "dcbackup");
    }

    #[test]
    fn one_sims3pack_covering_multiple_matches_is_listed_once() {
        let identity_a = logical_identity("0x034AEECB-0x00000000-0x1111111111111111").unwrap();
        let identity_b = logical_identity("0x034AEECB-0x00000000-0x2222222222222222").unwrap();
        let candidates = vec![
            detected_for_source(
                "downloads",
                "same-download",
                "Bundle",
                vec![identity_a.clone(), identity_b.clone()],
            ),
            detected_for_source("dcbackup", "installed-a", "Hair A", vec![identity_a]),
            detected_for_source("dccache", "installed-b", "Hair B", vec![identity_b]),
        ];

        let items = deduplicate_detected_candidates(candidates);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "same-download");
    }

    #[test]
    fn disabled_source_is_not_enabled_for_scanning() {
        let payload = VerifyPayload {
            input_file: "Sim.package".to_string(),
            mods_folder: None,
            downloads_folder: Some("Downloads".to_string()),
            dcbackup_folder: Some("DCBackup".to_string()),
            dccache_folder: Some("DCCache".to_string()),
            downloads_enabled: true,
            dcbackup_enabled: false,
            dccache_enabled: true,
            organize_by_usage: false,
            language: "en".to_string(),
        };

        assert!(source_is_enabled(&payload, "downloads"));
        assert!(!source_is_enabled(&payload, "dcbackup"));
        assert!(source_is_enabled(&payload, "dccache"));
    }

    #[test]
    fn mods_output_does_not_duplicate_packages_folder() {
        let root = Path::new("C:/Game/Mods");
        let source = Path::new("C:/Game/Mods/Packages/Hair/Hair.package");
        assert_eq!(mods_output_relative_dir(root, source), "Packages/Hair");

        let packages_root = Path::new("C:/Game/Mods/Packages");
        assert_eq!(
            mods_output_relative_dir(packages_root, source),
            "Packages/Hair"
        );
    }

    #[test]
    fn copy_tree_preserves_mods_and_places_installed_sources_correctly() {
        let temp = temporary_test_dir("copy_tree");
        let hair = temp.join("Hair.package");
        let backup = temp.join("Backup.package");
        let download = temp.join("Creator.sims3pack");
        std::fs::write(&hair, b"hair").unwrap();
        std::fs::write(&backup, b"backup").unwrap();
        std::fs::write(&download, b"download").unwrap();

        let mut hair_item = found_for_source("mods", "hair", "Hair");
        hair_item.path = hair.display().to_string();
        hair_item.container_path = hair_item.path.clone();
        hair_item.output_rel_dir = "Packages/Hair".to_string();
        hair_item.output_file_name = "Hair.package".to_string();

        let mut backup_item = found_for_source("dcbackup", "backup", "Backup");
        backup_item.path = backup.display().to_string();
        backup_item.container_path = backup_item.path.clone();
        backup_item.output_rel_dir = "Packages/Packages (DCBackup)".to_string();
        backup_item.output_file_name = "Backup.package".to_string();

        let mut download_item = found_for_source("downloads", "download", "Creator");
        download_item.path = download.display().to_string();
        download_item.container_path = download_item.path.clone();
        download_item.output_rel_dir = "Downloads".to_string();
        download_item.output_file_name = "Creator.sims3pack".to_string();

        let root = temp.join("Output");
        prepare_output_tree(&root, &[hair_item, backup_item, download_item], None).unwrap();
        assert_eq!(
            std::fs::read(root.join("Packages/Hair/Hair.package")).unwrap(),
            b"hair"
        );
        assert_eq!(
            std::fs::read(root.join("Packages/Packages (DCBackup)/Backup.package")).unwrap(),
            b"backup"
        );
        assert_eq!(
            std::fs::read(root.join("Downloads/Creator.sims3pack")).unwrap(),
            b"download"
        );

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn merged_pattern_is_detected_as_logical_cc_and_extracted_without_siblings() {
        let temp = temporary_test_dir("merged_pattern_detection");
        let source = temp.join("merged-patterns.package");
        let pattern_a = 0xCAFEu64;
        let pattern_b = 0xBABEu64;
        write_test_package(
            &source,
            &[
                (TYPE_PATTERN, pattern_a, b"pattern-a"),
                (TYPE_PATTERN, pattern_b, b"pattern-b"),
            ],
        );

        let selected_key =
            format!("0x{TYPE_PATTERN:08X}-0x00000000-0x{pattern_a:016X}");
        let mut results = Vec::new();
        scan_package_container(
            &source,
            "mods",
            "Packages",
            false,
            false,
            &HashSet::from([selected_key]),
            &mut results,
            None,
            "en",
        );

        let items = deduplicate_detected_candidates(results);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].output_mode, "clone");

        let output = temp.join("Output");
        prepare_output_tree(&output, &items, None).unwrap();
        let created = WalkDir::new(output.join("Packages"))
            .into_iter()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .collect::<Vec<_>>();
        assert_eq!(created.len(), 1);

        let clone_bytes = read_dbpf_bytes_copy(&created[0].path().display().to_string()).unwrap();
        let clone = DBPF::new(&clone_bytes).unwrap();
        assert!(clone.files.iter().any(|entry| {
            entry.resource_type == TYPE_PATTERN && entry.instance == pattern_a
        }));
        assert!(!clone.files.iter().any(|entry| {
            entry.resource_type == TYPE_PATTERN && entry.instance == pattern_b
        }));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn merged_skin_clone_keeps_tone_companion_resources_like_splitter() {
        let temp = temporary_test_dir("merged_skin_tone_dependencies");
        let source = temp.join("merged-skins.package");

        let tone_a = 0xA100u64;
        let image_a = 0xA200u64;
        let tone_b = 0xB100u64;
        let image_b = 0xB200u64;
        let mut key_names = BTreeMap::new();
        // Technical suffix noise mirrors the cases handled by the Splitter's
        // normalized _KEY family names. Before this port, the Packer could keep
        // only TONE and drop its image resources from a merged clone.
        key_names.insert(tone_a, "CreatorA_Skin_XML".to_string());
        key_names.insert(image_a, "CreatorA_Skin_IMG".to_string());
        key_names.insert(tone_b, "CreatorB_Skin_XML".to_string());
        key_names.insert(image_b, "CreatorB_Skin_IMG".to_string());
        let key_data = build_key_data_from_names(&key_names);

        write_test_package(
            &source,
            &[
                (TYPE_SKINTONE, tone_a, b"tone-a"),
                (TYPE_IMG, image_a, b"image-a"),
                (TYPE_SKINTONE, tone_b, b"tone-b"),
                (TYPE_IMG, image_b, b"image-b"),
                (TYPE_KEY, 0, key_data.as_slice()),
            ],
        );

        let selected_key =
            format!("0x{TYPE_SKINTONE:08X}-0x00000000-0x{tone_a:016X}");
        let mut results = Vec::new();
        scan_package_container(
            &source,
            "mods",
            "Packages",
            false,
            false,
            &HashSet::from([selected_key]),
            &mut results,
            None,
            "en",
        );

        let items = deduplicate_detected_candidates(results);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].output_mode, "clone");

        let output = temp.join("Output");
        prepare_output_tree(&output, &items, None).unwrap();
        let created = WalkDir::new(output.join("Packages"))
            .into_iter()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .collect::<Vec<_>>();
        assert_eq!(created.len(), 1);

        let clone_bytes = read_dbpf_bytes_copy(&created[0].path().display().to_string()).unwrap();
        let clone = DBPF::new(&clone_bytes).unwrap();
        let clone_keys = clone.files.iter().map(key_string).collect::<HashSet<_>>();

        assert!(clone_keys.contains(&format!(
            "0x{TYPE_SKINTONE:08X}-0x00000000-0x{tone_a:016X}"
        )));
        assert!(clone_keys.contains(&format!(
            "0x{TYPE_IMG:08X}-0x00000000-0x{image_a:016X}"
        )));
        assert!(!clone_keys.contains(&format!(
            "0x{TYPE_SKINTONE:08X}-0x00000000-0x{tone_b:016X}"
        )));
        assert!(!clone_keys.contains(&format!(
            "0x{TYPE_IMG:08X}-0x00000000-0x{image_b:016X}"
        )));

        let cloned_names = raw_package_key_names(&clone);
        assert_eq!(
            cloned_names.get(&tone_a).map(String::as_str),
            Some("CreatorA_Skin_XML")
        );
        assert_eq!(
            cloned_names.get(&image_a).map(String::as_str),
            Some("CreatorA_Skin_IMG")
        );
        assert!(!cloned_names.contains_key(&tone_b));
        assert!(!cloned_names.contains_key(&image_b));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn merged_mods_container_becomes_one_selected_clone() {
        let temp = temporary_test_dir("merged_mods");
        let source = temp.join("merged.package");
        write_test_package(&source, &[(TYPE_OBJD, 1, b""), (TYPE_OBJD, 2, b"")]);
        let selected_key = format!("0x{TYPE_OBJD:08X}-0x00000000-0x0000000000000001");
        let mut results = Vec::new();
        scan_package_container(
            &source,
            "mods",
            "Packages/Hair",
            false,
            false,
            &HashSet::from([selected_key]),
            &mut results,
            None,
            "en",
        );

        let items = deduplicate_detected_candidates(results);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "merged");
        assert_eq!(items[0].output_mode, "clone");
        assert_eq!(items[0].output_rel_dir, "Packages/Hair");

        let output = temp.join("Output");
        prepare_output_tree(&output, &items, None).unwrap();
        let created = WalkDir::new(output.join("Packages/Hair"))
            .into_iter()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .collect::<Vec<_>>();
        assert_eq!(created.len(), 1);
        assert_ne!(created[0].file_name().to_string_lossy(), "merged.package");

        let clone_bytes = read_dbpf_bytes_copy(&created[0].path().display().to_string()).unwrap();
        let clone = DBPF::new(&clone_bytes).unwrap();
        assert!(clone.files.iter().any(|entry| entry.instance == 1));
        assert!(!clone.files.iter().any(|entry| entry.instance == 2));

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn dccache_clone_and_zip_contain_only_selected_logical_resource() {
        let temp = temporary_test_dir("dccache_clone");
        let source = temp.join("dcdb0.dbc");
        let selected_instance = 1u64;
        let unrelated_instance = 2u64;
        write_test_package(
            &source,
            &[
                (TYPE_XML, selected_instance, b"<selected />"),
                (TYPE_XML, unrelated_instance, b"<unrelated />"),
            ],
        );

        let item = FoundPackage {
            id: "dccache|selected".to_string(),
            name: "Selected CC".to_string(),
            path: source.display().to_string(),
            container_path: source.display().to_string(),
            source_type: "dccache".to_string(),
            output_mode: "clone".to_string(),
            output_rel_dir: "Packages/Packages (DCCache)".to_string(),
            output_file_name: "Selected CC.package".to_string(),
            selected_keys: vec![format!(
                "0x{TYPE_XML:08X}-0x00000000-0x{selected_instance:016X}"
            )],
            preview_key: None,
            details: String::new(),
            usage_label: None,
            content_categories: Vec::new(),
            preserve_selected_keys: false,
        };

        let output_root = temp.join("Output").join("Test Sim");
        prepare_output_tree(&output_root, &[item], None).unwrap();
        let clone_path = output_root
            .join("Packages")
            .join("Packages (DCCache)")
            .join("Selected CC.package");
        let clone_bytes = read_dbpf_bytes_copy(&clone_path.display().to_string()).unwrap();
        let clone = DBPF::new(&clone_bytes).unwrap();
        let clone_instances = clone
            .files
            .iter()
            .map(|entry| entry.instance)
            .collect::<HashSet<_>>();
        assert!(clone_instances.contains(&selected_instance));
        assert!(!clone_instances.contains(&unrelated_instance));

        let zip_path = temp.join("Test Sim.zip");
        zip_tree(&output_root, &zip_path).unwrap();
        let zip_file = File::open(&zip_path).unwrap();
        let mut archive = zip::ZipArchive::new(zip_file).unwrap();
        let names = (0..archive.len())
            .map(|index| archive.by_index(index).unwrap().name().to_string())
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            vec!["Test Sim/Packages/Packages (DCCache)/Selected CC.package"]
        );

        std::fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn verify_route_uses_specialized_saved_sim_verifier() {
        let base = VerifyPayload {
            input_file: "Example.sim".to_string(),
            mods_folder: None,
            downloads_folder: None,
            dcbackup_folder: None,
            dccache_folder: None,
            downloads_enabled: false,
            dcbackup_enabled: false,
            dccache_enabled: false,
            organize_by_usage: false,
            language: "en".to_string(),
        };
        assert_eq!(verify_route(&base), VerifyRoute::SavedSim);

        let mut standard = base;
        standard.input_file = "Example.package".to_string();
        assert_eq!(verify_route(&standard), VerifyRoute::Standard);

        standard.organize_by_usage = true;
        assert_eq!(verify_route(&standard), VerifyRoute::Usage);
    }


    #[test]
    fn verify_stats_reports_missing_references_without_counting_context_duplicates() {
        let found_key = "0x034AEECB-0x00000000-0x0000000000000001".to_string();
        let missing_key = "0x034AEECB-0x00000000-0x0000000000000002".to_string();
        let find_keys = HashSet::from([found_key.clone(), missing_key.clone()]);
        let item = test_found("Hair", "Hair.package", vec![&found_key]);

        let context_a = UsageContext::Sim {
            sim_id: 1,
            sim_name: "Sim [0001]".to_string(),
            household_id: None,
            household_name: None,
            is_npc: false,
        };
        let context_b = UsageContext::Sim {
            sim_id: 2,
            sim_name: "Sim [0002]".to_string(),
            household_id: None,
            household_name: None,
            is_npc: false,
        };
        let usage = InputUsageData {
            all_keys: find_keys.clone(),
            usage: vec![
                UsageReference {
                    key: found_key.clone(),
                    context: context_a,
                },
                UsageReference {
                    key: found_key,
                    context: context_b,
                },
            ],
        };

        let stats = verify_stats_for_items(&find_keys, &[item], 3, Some(&usage));
        assert_eq!(stats.referenced_keys, 2);
        assert_eq!(stats.matched_keys, 1);
        assert_eq!(stats.missing_keys, vec![missing_key]);
        assert_eq!(stats.found_items, 1);
        assert_eq!(stats.suppressed_candidates, 3);
        assert_eq!(stats.sim_contexts, 2);
    }

#[test]
    fn save_usage_preserves_two_sim_references_without_duplicating_shared_cc() {
        let temp = temporary_test_dir("save_usage_two_sims");
        let save = temp.join("Sunset Valley.sims3");
        create_dir_all(&save).unwrap();

        let simo_a = ResourceKeyParts {
            resource_type: TYPE_SIMO,
            resource_group: 0,
            instance: 0x101,
        };
        let simo_b = ResourceKeyParts {
            resource_type: TYPE_SIMO,
            resource_group: 0,
            instance: 0x202,
        };
        let shared_hair = ResourceKeyParts {
            resource_type: TYPE_CASP,
            resource_group: 0,
            instance: 0x9999,
        };

        write_test_package(
            &save.join("TravelDB.package"),
            &[
                (TYPE_SIME, 0xAAA1, &tgi_sime_fixture(&[simo_a])),
                (TYPE_SIME, 0xBBB2, &tgi_sime_fixture(&[simo_b])),
            ],
        );
        write_test_package(
            &save.join("SunsetExportDB.package"),
            &[
                (TYPE_SIMO, simo_a.instance, &simo_fixture(&[shared_hair])),
                (TYPE_SIMO, simo_b.instance, &simo_fixture(&[shared_hair])),
            ],
        );
        write_test_package(&save.join("Sunset Valley.nhd"), &[(TYPE_REFS, 1, b"")]);

        let usage = SaveGameReader::usage_data(&save).unwrap();
        let item = test_found(
            "HairShared",
            "C:/Mods/HairShared.package",
            vec![&key_string_from_parts(shared_hair)],
        );
        let scoped = apply_usage_contexts_to_found_items(vec![item], &usage);
        // One physical package can belong to two Sims. Export it only once,
        // preserve both usage contexts, and keep the item in the shared folder.
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].output_rel_dir, "Packages/Shared CC");
        let usage_label = scoped[0].usage_label.as_deref().unwrap_or_default();
        assert!(usage_label.contains("Sim: Sim [AAA1]"));
        assert!(usage_label.contains("Sim: Sim [BBB2]"));
        std::fs::remove_dir_all(temp).unwrap();
    }

#[test]
    fn usage_paths_hide_storage_bucket_names_but_keep_meaningful_subfolders() {
        let context = UsageContext::Sim {
            sim_id: 0xAAAA,
            sim_name: "Sim [AAAA]".to_string(),
            household_id: None,
            household_name: None,
            is_npc: false,
        };

        assert_eq!(
            usage_relative_dir(&context, "Packages/Packages (DCBackup)"),
            "Packages/Sim [AAAA]"
        );
        assert_eq!(
            usage_relative_dir(&context, "Packages/Packages (DCCache)"),
            "Packages/Sim [AAAA]"
        );
        assert_eq!(
            usage_relative_dir(&context, "Downloads"),
            "Packages/Sim [AAAA]"
        );
        assert_eq!(
            usage_relative_dir(&context, "Packages/Hair"),
            "Packages/Sim [AAAA]/Hair"
        );
    }

#[test]
    fn merged_casp_clone_keeps_direct_dependencies_only() {
        let temp = temporary_test_dir("merged_casp_dependencies");
        let source = temp.join("merged.package");

        let casp_instance = 0x100u64;
        let dependency_instance = 0x200u64;
        let unrelated_instance = 0x300u64;
        let mut casp_data = vec![0u8; 9];
        casp_data[4..8].copy_from_slice(&0i32.to_le_bytes());
        casp_data[8] = 1;
        casp_data.extend_from_slice(&dependency_instance.to_le_bytes());
        casp_data.extend_from_slice(&0u32.to_le_bytes());
        casp_data.extend_from_slice(&TYPE_BBLN.to_le_bytes());

        write_test_package(
            &source,
            &[
                (TYPE_CASP, casp_instance, casp_data.as_slice()),
                (TYPE_BBLN, dependency_instance, b""),
                (TYPE_BBLN, unrelated_instance, b""),
            ],
        );

        let bytes = read_dbpf_bytes_copy(&source.display().to_string()).unwrap();
        let package = DBPF::new(&bytes).unwrap();
        let selected = HashSet::from([format!(
            "0x{TYPE_CASP:08X}-0x00000000-0x{casp_instance:016X}"
        )]);
        let closure = collect_clone_keys(&package, &selected, false).unwrap();

        assert!(closure.contains(&format!(
            "0x{TYPE_CASP:08X}-0x00000000-0x{casp_instance:016X}"
        )));
        assert!(closure.contains(&format!(
            "0x{TYPE_BBLN:08X}-0x00000000-0x{dependency_instance:016X}"
        )));
        assert!(!closure.contains(&format!(
            "0x{TYPE_BBLN:08X}-0x00000000-0x{unrelated_instance:016X}"
        )));
        std::fs::remove_dir_all(temp).unwrap();
    }

#[test]
    fn merged_face_clone_keeps_bgeo_and_fbln_dependencies() {
        let temp = temporary_test_dir("merged_face_dependencies");
        let source = temp.join("merged.package");

        let face_instance = 0x110u64;
        let bgeo_instance = 0x220u64;
        let fbln_instance = 0x330u64;
        let unrelated_instance = 0x440u64;
        let face_data = format!(
            "0x{TYPE_BGEO:08X}-0x00000000-0x{bgeo_instance:016X} \
             0x{TYPE_FBLN:08X}-0x00000000-0x{fbln_instance:016X}"
        );

        write_test_package(
            &source,
            &[
                (TYPE_FACE, face_instance, face_data.as_bytes()),
                (TYPE_BGEO, bgeo_instance, b""),
                (TYPE_FBLN, fbln_instance, b""),
                (TYPE_BGEO, unrelated_instance, b""),
            ],
        );

        let bytes = read_dbpf_bytes_copy(&source.display().to_string()).unwrap();
        let package = DBPF::new(&bytes).unwrap();
        let selected = HashSet::from([format!(
            "0x{TYPE_FACE:08X}-0x00000000-0x{face_instance:016X}"
        )]);
        let closure = collect_clone_keys(&package, &selected, false).unwrap();

        assert!(closure.contains(&format!(
            "0x{TYPE_BGEO:08X}-0x00000000-0x{bgeo_instance:016X}"
        )));
        assert!(closure.contains(&format!(
            "0x{TYPE_FBLN:08X}-0x00000000-0x{fbln_instance:016X}"
        )));
        assert!(!closure.contains(&format!(
            "0x{TYPE_BGEO:08X}-0x00000000-0x{unrelated_instance:016X}"
        )));
        std::fs::remove_dir_all(temp).unwrap();
    }

#[test]
    fn merged_object_clone_follows_objk_vpxy_model_geometry_and_texture_chain() {
        let temp = temporary_test_dir("merged_object_dependencies");
        let source = temp.join("merged.package");

        let object_instance = 0x120u64;
        let vpxy_instance = 0x230u64;
        let modl_instance = 0x340u64;
        let mlod_instance = 0x450u64;
        let geom_instance = 0x560u64;
        let txtc_instance = 0x670u64;
        let unrelated_instance = 0x780u64;

        let objk_data = format!(
            "0x{TYPE_VPXY:08X}-0x00000000-0x{vpxy_instance:016X}"
        );
        let vpxy_data = format!(
            "0x{TYPE_MODL:08X}-0x00000000-0x{modl_instance:016X}"
        );
        let modl_data = format!(
            "0x{TYPE_MLOD:08X}-0x00000000-0x{mlod_instance:016X} \
             0x{TYPE_GEOM:08X}-0x00000000-0x{geom_instance:016X} \
             0x{TYPE_TXTC:08X}-0x00000000-0x{txtc_instance:016X}"
        );

        write_test_package(
            &source,
            &[
                (TYPE_OBJD, object_instance, b""),
                (TYPE_OBJK, object_instance, objk_data.as_bytes()),
                (TYPE_VPXY, vpxy_instance, vpxy_data.as_bytes()),
                (TYPE_MODL, modl_instance, modl_data.as_bytes()),
                (TYPE_MLOD, mlod_instance, b""),
                (TYPE_GEOM, geom_instance, b""),
                (TYPE_TXTC, txtc_instance, b""),
                (TYPE_GEOM, unrelated_instance, b""),
            ],
        );

        let bytes = read_dbpf_bytes_copy(&source.display().to_string()).unwrap();
        let package = DBPF::new(&bytes).unwrap();
        let selected = HashSet::from([format!(
            "0x{TYPE_OBJD:08X}-0x00000000-0x{object_instance:016X}"
        )]);
        let closure = collect_clone_keys(&package, &selected, false).unwrap();

        for (resource_type, instance) in [
            (TYPE_OBJD, object_instance),
            (TYPE_OBJK, object_instance),
            (TYPE_VPXY, vpxy_instance),
            (TYPE_MODL, modl_instance),
            (TYPE_MLOD, mlod_instance),
            (TYPE_GEOM, geom_instance),
            (TYPE_TXTC, txtc_instance),
        ] {
            assert!(
                closure.contains(&format!(
                    "0x{resource_type:08X}-0x00000000-0x{instance:016X}"
                )),
                "missing dependency type 0x{resource_type:08X}, instance 0x{instance:016X}"
            );
        }
        assert!(!closure.contains(&format!(
            "0x{TYPE_GEOM:08X}-0x00000000-0x{unrelated_instance:016X}"
        )));
        std::fs::remove_dir_all(temp).unwrap();
    }

}
