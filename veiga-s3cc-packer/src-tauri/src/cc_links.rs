use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{create_dir_all, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use calamine::{open_workbook_auto, Reader};
use csv::{ReaderBuilder, WriterBuilder};
use rust_xlsxwriter::Workbook;
use serde::{Deserialize, Serialize};
use strsim::jaro_winkler;

use crate::commands::FoundPackage;

const POSSIBLE_MATCH_THRESHOLD: f64 = 0.90;

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct CatalogMetadata {
    #[serde(default, rename = "type")]
    pub type_name: String,
    #[serde(default)]
    pub resource_type: String,
    #[serde(default)]
    pub instance: String,
    #[serde(default)]
    pub tgi: String,
}

#[derive(Debug, Clone)]
struct CatalogEntry {
    creator: String,
    file_name: String,
    url: String,
    tumblr_handle: String,
    metadata: CatalogMetadata,
    normalized_name: String,
    catalog_row: u32,
}

#[derive(Debug, Clone)]
struct CatalogTarget {
    id: String,
    detected_name: String,
    output_file_name: String,
    aliases: Vec<String>,
    used_by: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CatalogCreatorProfile {
    pub creator: String,
    pub tumblr_handle: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CatalogCandidate {
    pub creator: String,
    pub file_name: String,
    pub url: String,
    #[serde(default)]
    pub tumblr_handle: String,
    #[serde(flatten, default)]
    pub metadata: CatalogMetadata,
    #[serde(default)]
    pub catalog_row: Option<u32>,
    pub score: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CatalogMatchRow {
    pub id: String,
    pub detected_name: String,
    pub output_file_name: String,
    pub creator: String,
    pub catalog_file_name: String,
    pub url: String,
    #[serde(default)]
    pub tumblr_handle: String,
    #[serde(flatten, default)]
    pub metadata: CatalogMetadata,
    #[serde(default)]
    pub catalog_row: Option<u32>,
    pub status: String,
    pub score: f64,
    pub used_by: Vec<String>,
    pub alternatives: Vec<CatalogCandidate>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogMatchPayload {
    pub master_file: String,
    pub items: Vec<FoundPackage>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogMatchResult {
    pub rows: Vec<CatalogMatchRow>,
    pub master_entries: usize,
    pub matched: usize,
    pub possible: usize,
    pub missing: usize,
    pub creator_profiles: Vec<CatalogCreatorProfile>,
}
fn default_export_language() -> String {
    "en".to_string()
}

fn default_export_mode() -> String {
    "standard".to_string()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogExportPayload {
    #[serde(default)]
    pub destination_folder: String,
    #[serde(default)]
    pub output_file: String,
    #[serde(default)]
    pub master_file: String,
    pub input_file: String,
    pub format: String,
    #[serde(default = "default_export_mode")]
    pub export_mode: String,
    #[serde(default = "default_export_language")]
    pub language: String,
    pub rows: Vec<CatalogMatchRow>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogExportResult {
    pub path: String,
    pub missing_path: Option<String>,
    pub exported_items: usize,
    pub missing_items: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSavePayload {
    pub master_file: String,
    pub rows: Vec<CatalogMatchRow>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSaveResult {
    pub path: String,
    pub backup_path: String,
    pub updated: usize,
    pub added: usize,
}

fn normalize_header(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect()
}

fn strip_cc_extension(value: &str) -> String {
    let trimmed = value.trim();
    let lower = trimmed.to_lowercase();
    for ext in [".sims3pack", ".package"] {
        if lower.ends_with(ext) {
            return trimmed[..trimmed.len() - ext.len()].to_string();
        }
    }
    trimmed.to_string()
}

fn normalize_cc_name(value: &str) -> String {
    strip_cc_extension(value)
        .to_lowercase()
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}

fn detected_catalog_indices(headers: &[String]) -> Option<(usize, usize, usize, Option<usize>)> {
    let normalized = headers
        .iter()
        .map(|h| normalize_header(h))
        .collect::<Vec<_>>();

    let find = |aliases: &[&str]| {
        normalized
            .iter()
            .position(|header| aliases.iter().any(|alias| header == alias))
    };

    let creator = find(&[
        "creator",
        "creatorname",
        "creatorconverter",
        "creatororconverter",
        "creatorandconverter",
        "author",
        "criador",
        "criadorconversor",
        "criadorouconversor",
        "autor",
        "nomecriador",
        "creador",
        "creadorconvertidor",
        "creadoroconvertidor",
        "autorcreador",
        "nombrecreador",
    ]);
    let file_name = find(&[
        "filename",
        "file",
        "item",
        "itemname",
        "name",
        "nomearquivo",
        "nomedoarquivo",
        "nomeficheiro",
        "nomedoficheiro",
        "nomeitem",
        "nomedoitem",
        "nombrearchivo",
        "nombredelarchivo",
        "nombreitem",
        "nombredelitem",
        "elemento",
        "nombreelemento",
    ]);
    let url = find(&[
        "url",
        "link",
        "source",
        "sourceurl",
        "downloadurl",
        "downloadlink",
        "origem",
        "fonte",
        "enlace",
        "vinculo",
        "fuente",
        "urlfuente",
        "enlacededescarga",
        "urldedescarga",
    ]);
    let tumblr_handle = find(&[
        "tumblr",
        "tumblrhandle",
        "tumblrusername",
        "tumblruser",
        "tumblrname",
        "tumblraccount",
        "tumblrcreator",
    ]);

    match (creator, file_name, url) {
        (Some(c), Some(f), Some(u)) => Some((c, f, u, tumblr_handle)),
        _ => None,
    }
}

fn catalog_indices(headers: &[String]) -> (usize, usize, usize, Option<usize>) {
    detected_catalog_indices(headers).unwrap_or((0, 1, 2, None))
}

fn optional_catalog_indices(headers: &[String]) -> (Option<usize>, Option<usize>, Option<usize>, Option<usize>) {
    let normalized = headers.iter().map(|h| normalize_header(h)).collect::<Vec<_>>();
    let find = |aliases: &[&str]| {
        normalized.iter().position(|header| aliases.iter().any(|alias| header == alias))
    };
    (
        find(&["type", "tipo", "category", "categoria", "contenttype", "tipodeconteudo", "tipodecontenido"]),
        find(&["resourcetype", "tipoderecurso", "tiporecurso", "tipoderecursointerno"]),
        find(&["instance", "instanceid", "instancia", "idinstancia"]),
        find(&["tgi", "resourcekey", "resourceid", "chavederecurso", "claverecurso"]),
    )
}

// A catalog may contain a title, notes or empty lines above its real header.
// Search for a complete, recognized header first; preserve headerless catalogs
// by treating the first nonempty row as data if none can be identified.
fn catalog_header_position(rows: &[Vec<String>]) -> Result<(usize, bool), String> {
    let first_nonempty = rows.iter()
        .position(|row| row.iter().any(|cell| !cell.trim().is_empty()))
        .ok_or_else(|| "The catalog is empty.".to_string())?;
    if let Some(header) = rows.iter().position(|row| detected_catalog_indices(row).is_some()) {
        Ok((header, true))
    } else {
        Ok((first_nonempty, false))
    }
}

fn entries_from_rows_with_offset(
    rows: Vec<Vec<String>>,
    row_offset: u32,
) -> Result<Vec<CatalogEntry>, String> {
    let rows = rows
        .into_iter()
        .enumerate()
        .filter(|(_, row)| row.iter().any(|cell| !cell.trim().is_empty()))
        .collect::<Vec<_>>();

    if rows.is_empty() {
        return Err("The catalog is empty.".to_string());
    }

    let header_rows = rows.iter().map(|(_, row)| row.clone()).collect::<Vec<_>>();
    let (header_position, has_headers) = catalog_header_position(&header_rows)?;
    let first_row = &header_rows[header_position];
    if first_row.len() < 3 {
        return Err(
            "The catalog needs at least three columns: Creator, File Name and URL.".to_string(),
        );
    }

    let (creator_idx, file_idx, url_idx, tumblr_idx) = catalog_indices(first_row);
    let (type_idx, resource_type_idx, instance_idx, tgi_idx) = optional_catalog_indices(first_row);
    let data_start = if has_headers { header_position + 1 } else { 0 };
    let required_max = creator_idx.max(file_idx).max(url_idx);

    let mut entries = Vec::new();
    for (relative_row, row) in rows.into_iter().skip(data_start) {
        if row.len() <= required_max {
            continue;
        }
        let file_name = row[file_idx].trim().to_string();
        if file_name.is_empty() {
            continue;
        }
        let normalized_name = normalize_cc_name(&file_name);
        if normalized_name.is_empty() {
            continue;
        }
        entries.push(CatalogEntry {
            creator: row[creator_idx].trim().to_string(),
            file_name,
            url: row[url_idx].trim().to_string(),
            tumblr_handle: tumblr_idx
                .and_then(|index| row.get(index))
                .map(|value| value.trim().trim_start_matches('@').to_string())
                .unwrap_or_default(),
            metadata: CatalogMetadata {
                type_name: type_idx.and_then(|index| row.get(index)).map(|v| v.trim().to_string()).unwrap_or_default(),
                resource_type: resource_type_idx.and_then(|index| row.get(index)).map(|v| v.trim().to_string()).unwrap_or_default(),
                instance: instance_idx.and_then(|index| row.get(index)).map(|v| v.trim().to_string()).unwrap_or_default(),
                tgi: tgi_idx.and_then(|index| row.get(index)).map(|v| v.trim().to_string()).unwrap_or_default(),
            },
            normalized_name,
            catalog_row: row_offset + relative_row as u32 + 1,
        });
    }

    if entries.is_empty() {
        return Err("No usable catalog entries were found.".to_string());
    }

    Ok(entries)
}

fn entries_from_rows(rows: Vec<Vec<String>>) -> Result<Vec<CatalogEntry>, String> {
    entries_from_rows_with_offset(rows, 0)
}

fn read_csv_catalog(path: &Path) -> Result<Vec<CatalogEntry>, String> {
    let sample = std::fs::read(path).map_err(|e| format!("Could not open CSV catalog: {e}"))?;
    let delimiter = detect_csv_delimiter_from_bytes(&sample);

    let mut reader = ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .has_headers(false)
        .from_reader(sample.as_slice());

    let rows = reader
        .records()
        .map(|record| {
            record
                .map(|record| record.iter().map(str::to_string).collect::<Vec<_>>())
                .map_err(|e| format!("Could not read CSV row: {e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    entries_from_rows(rows)
}

fn read_workbook_catalog(path: &Path) -> Result<Vec<CatalogEntry>, String> {
    let mut workbook =
        open_workbook_auto(path).map_err(|e| format!("Could not open spreadsheet: {e}"))?;
    let range = workbook
        .worksheet_range_at(0)
        .ok_or_else(|| "The spreadsheet does not contain a worksheet.".to_string())?
        .map_err(|e| format!("Could not read the first worksheet: {e}"))?;

    let row_offset = range.start().map(|(row, _)| row).unwrap_or(0);
    let rows = range
        .rows()
        .map(|row| row.iter().map(|cell| cell.to_string()).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    entries_from_rows_with_offset(rows, row_offset)
}

fn read_catalog(path: &Path) -> Result<Vec<CatalogEntry>, String> {
    if !path.is_file() {
        return Err("Master catalog file not found.".to_string());
    }
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match extension.as_str() {
        "csv" => read_csv_catalog(path),
        "xlsx" | "xls" | "xlsb" | "ods" => read_workbook_catalog(path),
        _ => Err("Unsupported catalog format. Use CSV, XLSX, XLS, XLSB or ODS.".to_string()),
    }
}

fn used_by_label(item: &FoundPackage) -> Option<String> {
    if !item.details.contains("Usage:") {
        return None;
    }

    let rel = item
        .output_rel_dir
        .replace('\\', "/")
        .trim_matches('/')
        .to_string();
    let rel = rel.strip_prefix("Packages/").unwrap_or(&rel);
    let parts = rel
        .split('/')
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>();

    if parts.is_empty() {
        return None;
    }

    if parts[0].eq_ignore_ascii_case("NPC") && parts.len() >= 2 {
        return Some(format!("NPC / {}", parts[1]));
    }
    if parts[0].starts_with("Household ") && parts.len() >= 2 {
        return Some(format!("{} / {}", parts[0], parts[1]));
    }
    if matches!(parts[0], "Community Lots" | "Residential Lots") && parts.len() >= 2 {
        return Some(format!("{} / {}", parts[0], parts[1]));
    }

    Some(parts[0].to_string())
}

fn target_aliases(item: &FoundPackage) -> Vec<String> {
    let mut aliases = vec![
        item.output_file_name.clone(),
        item.name.clone(),
        Path::new(&item.path)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default(),
    ];
    aliases.retain(|alias| !alias.trim().is_empty());

    let mut seen = HashSet::new();
    aliases.retain(|alias| seen.insert(normalize_cc_name(alias)));
    aliases
}

fn catalog_targets(items: &[FoundPackage]) -> Vec<CatalogTarget> {
    let mut targets: BTreeMap<String, CatalogTarget> = BTreeMap::new();

    for item in items {
        let normalized_output = normalize_cc_name(&item.output_file_name);
        let key = format!(
            "{}|{}",
            item.container_path.to_lowercase(),
            if normalized_output.is_empty() {
                normalize_cc_name(&item.name)
            } else {
                normalized_output
            }
        );

        let usage = used_by_label(item);
        let target = targets.entry(key).or_insert_with(|| CatalogTarget {
            id: item.id.clone(),
            detected_name: if item.name.trim().is_empty() {
                item.output_file_name.clone()
            } else {
                item.name.clone()
            },
            output_file_name: item.output_file_name.clone(),
            aliases: target_aliases(item),
            used_by: Vec::new(),
        });

        for alias in target_aliases(item) {
            if !target
                .aliases
                .iter()
                .any(|existing| normalize_cc_name(existing) == normalize_cc_name(&alias))
            {
                target.aliases.push(alias);
            }
        }
        if let Some(usage) = usage {
            if !target.used_by.iter().any(|existing| existing == &usage) {
                target.used_by.push(usage);
            }
        }
    }

    targets
        .into_values()
        .map(|mut target| {
            target.used_by.sort_by_key(|value| value.to_lowercase());
            target
        })
        .collect()
}

fn unique_candidates(candidates: Vec<CatalogCandidate>) -> Vec<CatalogCandidate> {
    let mut out: Vec<CatalogCandidate> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for candidate in candidates {
        let key = format!(
            "{}|{}|{}",
            candidate.creator.to_lowercase(),
            normalize_cc_name(&candidate.file_name),
            candidate.url.to_lowercase()
        );
        if let Some(index) = seen.get(&key).copied() {
            if out[index].tumblr_handle.trim().is_empty() && !candidate.tumblr_handle.trim().is_empty() {
                out[index].tumblr_handle = candidate.tumblr_handle.clone();
            }
            if out[index].metadata.type_name.trim().is_empty() && !candidate.metadata.type_name.trim().is_empty() {
                out[index].metadata.type_name = candidate.metadata.type_name.clone();
            }
            if out[index].metadata.resource_type.trim().is_empty() && !candidate.metadata.resource_type.trim().is_empty() {
                out[index].metadata.resource_type = candidate.metadata.resource_type.clone();
            }
            if out[index].metadata.instance.trim().is_empty() && !candidate.metadata.instance.trim().is_empty() {
                out[index].metadata.instance = candidate.metadata.instance.clone();
            }
            if out[index].metadata.tgi.trim().is_empty() && !candidate.metadata.tgi.trim().is_empty() {
                out[index].metadata.tgi = candidate.metadata.tgi.clone();
            }
        } else {
            seen.insert(key, out.len());
            out.push(candidate);
        }
    }
    out
}

fn catalog_name_similarity(alias: &str, entry: &CatalogEntry) -> f64 {
    let mut score = jaro_winkler(alias, &entry.normalized_name);
    let creator = normalize_cc_name(&entry.creator);

    // A common personal-library convention is to prefix a creator name to the
    // original filename. Treat that as a strong *possible* match, never as an
    // automatic exact match.
    if !creator.is_empty() {
        if let Some(stripped) = alias.strip_prefix(&creator) {
            if stripped.len() >= 4 {
                score = score.max(jaro_winkler(stripped, &entry.normalized_name));
            }
        }
    }

    let (shorter, longer) = if alias.len() <= entry.normalized_name.len() {
        (alias, entry.normalized_name.as_str())
    } else {
        (entry.normalized_name.as_str(), alias)
    };
    if shorter.len() >= 6
        && longer.contains(shorter)
        && (shorter.len() as f64 / longer.len() as f64) >= 0.65
    {
        score = score.max(0.96);
    }

    score
}

fn match_target(target: &CatalogTarget, entries: &[CatalogEntry]) -> CatalogMatchRow {
    let alias_norms = target
        .aliases
        .iter()
        .map(|alias| normalize_cc_name(alias))
        .filter(|alias| !alias.is_empty())
        .collect::<HashSet<_>>();

    let mut exact = entries
        .iter()
        .filter(|entry| alias_norms.contains(&entry.normalized_name))
        .map(|entry| CatalogCandidate {
            creator: entry.creator.clone(),
            file_name: entry.file_name.clone(),
            url: entry.url.clone(),
            tumblr_handle: entry.tumblr_handle.clone(),
            metadata: entry.metadata.clone(),
            catalog_row: Some(entry.catalog_row),
            score: 1.0,
        })
        .collect::<Vec<_>>();
    exact = unique_candidates(exact);

    if exact.len() == 1 {
        let candidate = exact.remove(0);
        return CatalogMatchRow {
            id: target.id.clone(),
            detected_name: target.detected_name.clone(),
            output_file_name: target.output_file_name.clone(),
            creator: candidate.creator.clone(),
            catalog_file_name: candidate.file_name.clone(),
            url: candidate.url.clone(),
            tumblr_handle: candidate.tumblr_handle.clone(),
            metadata: candidate.metadata.clone(),
            catalog_row: candidate.catalog_row,
            status: "matched".to_string(),
            score: 1.0,
            used_by: target.used_by.clone(),
            alternatives: vec![candidate],
        };
    }

    if exact.len() > 1 {
        let first = exact[0].clone();
        return CatalogMatchRow {
            id: target.id.clone(),
            detected_name: target.detected_name.clone(),
            output_file_name: target.output_file_name.clone(),
            creator: first.creator.clone(),
            catalog_file_name: first.file_name.clone(),
            url: first.url.clone(),
            tumblr_handle: first.tumblr_handle.clone(),
            metadata: first.metadata.clone(),
            catalog_row: first.catalog_row,
            status: "possible".to_string(),
            score: 1.0,
            used_by: target.used_by.clone(),
            alternatives: exact,
        };
    }

    let mut possible = Vec::new();
    for entry in entries {
        if entry.normalized_name.len() < 4 {
            continue;
        }
        let score = alias_norms
            .iter()
            .filter(|alias| alias.len() >= 4)
            .map(|alias| catalog_name_similarity(alias, entry))
            .fold(0.0_f64, f64::max);

        if score >= POSSIBLE_MATCH_THRESHOLD {
            possible.push(CatalogCandidate {
                creator: entry.creator.clone(),
                file_name: entry.file_name.clone(),
                url: entry.url.clone(),
                tumblr_handle: entry.tumblr_handle.clone(),
                metadata: entry.metadata.clone(),
                catalog_row: Some(entry.catalog_row),
                score,
            });
        }
    }
    possible.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.creator.to_lowercase().cmp(&b.creator.to_lowercase()))
            .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
    });
    possible = unique_candidates(possible);
    possible.truncate(5);

    if let Some(first) = possible.first().cloned() {
        CatalogMatchRow {
            id: target.id.clone(),
            detected_name: target.detected_name.clone(),
            output_file_name: target.output_file_name.clone(),
            creator: first.creator.clone(),
            catalog_file_name: first.file_name.clone(),
            url: first.url.clone(),
            tumblr_handle: first.tumblr_handle.clone(),
            metadata: first.metadata.clone(),
            catalog_row: first.catalog_row,
            status: "possible".to_string(),
            score: first.score,
            used_by: target.used_by.clone(),
            alternatives: possible,
        }
    } else {
        CatalogMatchRow {
            id: target.id.clone(),
            detected_name: target.detected_name.clone(),
            output_file_name: target.output_file_name.clone(),
            creator: String::new(),
            catalog_file_name: strip_cc_extension(&target.output_file_name),
            url: String::new(),
            tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
            catalog_row: None,
            status: "missing".to_string(),
            score: 0.0,
            used_by: target.used_by.clone(),
            alternatives: Vec::new(),
        }
    }
}

#[tauri::command]
pub async fn match_cc_catalog(payload: CatalogMatchPayload) -> Result<CatalogMatchResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let entries = read_catalog(Path::new(&payload.master_file))?;
        let mut profile_keys = BTreeSet::new();
        let mut creator_profiles = entries
            .iter()
            .filter_map(|entry| {
                let creator = entry.creator.trim();
                if creator.is_empty() {
                    return None;
                }
                let handle = entry.tumblr_handle.trim().trim_start_matches('@');
                let key = format!("{}|{}", creator.to_lowercase(), handle.to_lowercase());
                profile_keys.insert(key).then(|| CatalogCreatorProfile {
                    creator: creator.to_string(),
                    tumblr_handle: handle.to_string(),
                })
            })
            .collect::<Vec<_>>();
        creator_profiles.sort_by(|a, b| {
            a.creator
                .to_lowercase()
                .cmp(&b.creator.to_lowercase())
                .then_with(|| a.tumblr_handle.to_lowercase().cmp(&b.tumblr_handle.to_lowercase()))
        });

        let mut rows = catalog_targets(&payload.items)
            .iter()
            .map(|target| match_target(target, &entries))
            .collect::<Vec<_>>();

        rows.sort_by(|a, b| {
            a.creator
                .to_lowercase()
                .cmp(&b.creator.to_lowercase())
                .then_with(|| {
                    a.detected_name
                        .to_lowercase()
                        .cmp(&b.detected_name.to_lowercase())
                })
        });

        let matched = rows.iter().filter(|row| row.status == "matched").count();
        let possible = rows.iter().filter(|row| row.status == "possible").count();
        let missing = rows.iter().filter(|row| row.status == "missing").count();

        Ok(CatalogMatchResult {
            rows,
            master_entries: entries.len(),
            matched,
            possible,
            missing,
            creator_profiles,
        })
    })
    .await
    .map_err(|e| format!("Catalog matching task failed: {e}"))?
}

fn catalog_extension(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn is_writable_catalog(path: &Path) -> bool {
    matches!(catalog_extension(path).as_str(), "csv" | "xlsx")
}

fn catalog_backup_path(path: &Path, attempt: usize) -> Result<PathBuf, String> {
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    let stem = path.file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "catalog".to_string());
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?.as_nanos();
    let base = format!("{stem}.backup-{stamp}-{}-{attempt}", std::process::id());
    Ok(parent.join(if extension.is_empty() { base } else { format!("{base}.{extension}") }))
}

fn create_catalog_backup(path: &Path) -> Result<PathBuf, String> {
    use std::io::Write;
    // create_new prevents a concurrent or rapid save from silently replacing
    // an older backup. If copy/sync fails, the incomplete backup is removed.
    for attempt in 0..32 {
        let backup = catalog_backup_path(path, attempt)?;
        let file = match std::fs::OpenOptions::new().write(true).create_new(true).open(&backup) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Could not create catalog backup '{}': {error}", backup.display())),
        };
        let result = (|| -> std::io::Result<()> {
            let mut source = std::fs::File::open(path)?;
            let mut target = file;
            std::io::copy(&mut source, &mut target)?;
            target.flush()?;
            target.sync_all()
        })();
        match result {
            Ok(()) => return Ok(backup),
            Err(error) => {
                let _ = std::fs::remove_file(&backup);
                return Err(format!("Could not complete catalog backup '{}': {error}", backup.display()));
            }
        }
    }
    Err("Could not allocate a unique catalog backup after 32 attempts.".to_string())
}

// Staging stays in the destination directory so the final rename is on one
// filesystem; the extension stays .csv/.xlsx for workbook validation.
struct RemoveTemporaryCatalog(PathBuf);
impl Drop for RemoveTemporaryCatalog {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn unique_catalog_temp_path(path: &Path) -> Result<PathBuf, String> {
    let filename = path.file_stem()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "catalog".to_string());
    let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?.as_nanos();
    Ok(path.with_file_name(format!(
        "{filename}.veiga-tmp-{}-{nonce}.{ext}", std::process::id()
    )))
}

fn detect_csv_delimiter_from_bytes(bytes: &[u8]) -> u8 {
    // Titles and notes above the header may have zero delimiters. Inspect
    // multiple parsed records (including quoted CSV cells) instead of picking
    // a delimiter from the first nonempty line.
    let mut selected = b',';
    let mut best = (false, 0usize, 0usize);
    for delimiter in [b',', b';', b'\t'] {
        let mut reader = ReaderBuilder::new()
            .delimiter(delimiter)
            .flexible(true)
            .has_headers(false)
            .from_reader(bytes);
        let mut recognized_header = false;
        let mut data_rows = 0usize;
        let mut max_columns = 0usize;
        for record in reader.records().take(64) {
            let Ok(record) = record else { continue; };
            max_columns = max_columns.max(record.len());
            if record.len() >= 3 { data_rows += 1; }
            if !recognized_header {
                let cells = record.iter().map(str::to_owned).collect::<Vec<_>>();
                recognized_header = detected_catalog_indices(&cells).is_some();
            }
        }
        let score = (recognized_header, data_rows, max_columns);
        if score > best {
            best = score;
            selected = delimiter;
        }
    }
    selected
}

fn editable_catalog_rows(rows: &[CatalogMatchRow]) -> Vec<&CatalogMatchRow> {
    rows.iter()
        .filter(|row| row.status == "matched" && !row.catalog_file_name.trim().is_empty())
        .collect()
}

// Resolve by the current file identity rather than trusting a row number saved
// during an earlier catalog scan.  Row numbers are only hints: users may sort,
// insert or delete catalog rows before clicking Save.
fn resolve_catalog_row_index(
    rows: &[Vec<String>],
    file_idx: usize,
    row_offset: u32,
    row: &CatalogMatchRow,
) -> Result<Option<usize>, String> {
    let wanted = normalize_cc_name(&row.catalog_file_name);
    if wanted.is_empty() {
        return Err("Cannot update a catalog row without a file name.".to_string());
    }
    let matching = rows
        .iter()
        .enumerate()
        .filter(|(_, cells)| {
            cells
                .get(file_idx)
                .map(|value| normalize_cc_name(value) == wanted)
                .unwrap_or(false)
        })
        .map(|(index, _)| index)
        .collect::<Vec<_>>();

    match matching.as_slice() {
        [index] => Ok(Some(*index)),
        [] if row.catalog_row.is_none() => Ok(None), // new entry
        [] => Err(format!(
            "Catalog changed since matching: '{}' is no longer present. Reload the catalog before saving.",
            row.catalog_file_name
        )),
        _ => Err(format!(
            "Ambiguous catalog: '{}' appears on multiple rows. Resolve duplicates before saving.",
            row.catalog_file_name
        )),
    }
}

fn find_existing_csv_row(
    rows: &[Vec<String>],
    file_idx: usize,
    row: &CatalogMatchRow,
) -> Result<Option<usize>, String> {
    resolve_catalog_row_index(rows, file_idx, 0, row)
}

fn ensure_len(row: &mut Vec<String>, len: usize) {
    if row.len() < len {
        row.resize(len, String::new());
    }
}

fn save_csv_catalog(
    path: &Path,
    rows_to_save: &[&CatalogMatchRow],
) -> Result<(usize, usize), String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("Could not open CSV catalog for editing: {e}"))?;
    let delimiter = detect_csv_delimiter_from_bytes(&bytes);
    let mut reader = ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .has_headers(false)
        .from_reader(bytes.as_slice());
    let mut rows = reader
        .records()
        .map(|record| {
            record
                .map(|record| record.iter().map(str::to_string).collect::<Vec<_>>())
                .map_err(|e| format!("Could not read CSV row: {e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;

    let first_nonempty = rows
        .iter()
        .position(|row| row.iter().any(|cell| !cell.trim().is_empty()))
        .ok_or_else(|| "The catalog is empty.".to_string())?;
    let header_row = rows.iter()
        .position(|row| detected_catalog_indices(row).is_some())
        .unwrap_or(first_nonempty);
    let headers = rows[header_row].clone();
    let detected = detected_catalog_indices(&headers);
    let (creator_idx, file_idx, url_idx, mut tumblr_idx) = catalog_indices(&headers);
    let (mut type_idx, _, _, _) = optional_catalog_indices(&headers);
    let has_headers = detected.is_some();
    let mut next_extra_idx = rows[header_row].len();

    if tumblr_idx.is_none()
        && rows_to_save
            .iter()
            .any(|row| !row.tumblr_handle.trim().is_empty())
    {
        if !has_headers {
            return Err(
                "Tumblr Handle cannot be added safely to a headerless CSV catalog.".to_string(),
            );
        }
        let new_idx = next_extra_idx;
        next_extra_idx += 1;
        ensure_len(&mut rows[header_row], new_idx + 1);
        rows[header_row][new_idx] = "Tumblr Handle".to_string();
        tumblr_idx = Some(new_idx);
    }

    if type_idx.is_none()
        && rows_to_save
            .iter()
            .any(|row| !row.metadata.type_name.trim().is_empty())
    {
        if !has_headers {
            return Err("Type cannot be added safely to a headerless CSV catalog.".to_string());
        }
        let new_idx = next_extra_idx;
        ensure_len(&mut rows[header_row], new_idx + 1);
        rows[header_row][new_idx] = "Type".to_string();
        type_idx = Some(new_idx);
    }

    let required_len = 1 + creator_idx
        .max(file_idx)
        .max(url_idx)
        .max(tumblr_idx.unwrap_or(0))
        .max(type_idx.unwrap_or(0));
    let mut updated = 0usize;
    let mut added = 0usize;

    for row in rows_to_save {
        if let Some(index) = find_existing_csv_row(&rows, file_idx, row)? {
            ensure_len(&mut rows[index], required_len);
            rows[index][creator_idx] = row.creator.trim().to_string();
            rows[index][file_idx] = row.catalog_file_name.trim().to_string();
            rows[index][url_idx] = row.url.trim().to_string();
            if let Some(tumblr_col) = tumblr_idx {
                rows[index][tumblr_col] =
                    row.tumblr_handle.trim().trim_start_matches('@').to_string();
            }
            if let Some(type_col) = type_idx {
                rows[index][type_col] = row.metadata.type_name.trim().to_string();
            }
            updated += 1;
        } else {
            let mut new_row = vec![String::new(); required_len];
            new_row[creator_idx] = row.creator.trim().to_string();
            new_row[file_idx] = row.catalog_file_name.trim().to_string();
            new_row[url_idx] = row.url.trim().to_string();
            if let Some(tumblr_col) = tumblr_idx {
                new_row[tumblr_col] = row.tumblr_handle.trim().trim_start_matches('@').to_string();
            }
            if let Some(type_col) = type_idx {
                new_row[type_col] = row.metadata.type_name.trim().to_string();
            }
            rows.push(new_row);
            added += 1;
        }
    }

    let temp = unique_catalog_temp_path(path)?;
    let _temp_cleanup = RemoveTemporaryCatalog(temp.clone());
    {
        let staging_file = std::fs::OpenOptions::new()
            .write(true).create_new(true).open(&temp)
            .map_err(|e| format!("Could not create temporary CSV catalog: {e}"))?;
        let mut writer = WriterBuilder::new()
            .delimiter(delimiter)
            .flexible(true) // Title/notes above header may have fewer columns.
            .from_writer(staging_file);
        for row in &rows {
            writer
                .write_record(row)
                .map_err(|e| format!("Could not write CSV row: {e}"))?;
        }
        writer
            .flush()
            .map_err(|e| format!("Could not flush CSV catalog: {e}"))?;
    }

    read_csv_catalog(&temp).map_err(|e| format!("Temporary CSV validation failed: {e}"))?;

    std::fs::rename(&temp, path)
        .map_err(|e| format!("Could not replace CSV catalog '{}': {e}", path.display()))?;
    Ok((updated, added))
}

fn read_first_workbook_layout(
    path: &Path,
) -> Result<
    (
        Vec<Vec<String>>,
        u32,
        u32,
        usize,
        (usize, usize, usize, Option<usize>),
        bool,
    ),
    String,
> {
    let mut workbook =
        open_workbook_auto(path).map_err(|e| format!("Could not open spreadsheet: {e}"))?;
    let range = workbook
        .worksheet_range_at(0)
        .ok_or_else(|| "The spreadsheet does not contain a worksheet.".to_string())?
        .map_err(|e| format!("Could not read the first worksheet: {e}"))?;
    let (start_row, start_col) = range.start().unwrap_or((0, 0));
    let rows = range
        .rows()
        .map(|row| row.iter().map(|cell| cell.to_string()).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let (header_position, has_headers) = catalog_header_position(&rows)?;
    let indices = catalog_indices(&rows[header_position]);
    Ok((
        rows,
        start_row,
        start_col,
        header_position,
        indices,
        has_headers,
    ))
}

fn find_existing_xlsx_row(
    rows: &[Vec<String>],
    start_row: u32,
    file_idx: usize,
    row: &CatalogMatchRow,
) -> Result<Option<u32>, String> {
    resolve_catalog_row_index(rows, file_idx, start_row, row)?
        .map(|relative| {
            start_row
                .checked_add(relative as u32)
                .and_then(|index| index.checked_add(1))
                .ok_or_else(|| "Spreadsheet row number exceeds supported range.".to_string())
        })
        .transpose()
}

fn save_xlsx_catalog(
    path: &Path,
    rows_to_save: &[&CatalogMatchRow],
) -> Result<(usize, usize), String> {
    let (
        rows,
        start_row,
        start_col,
        first_nonempty,
        (creator_idx, file_idx, url_idx, mut tumblr_idx),
        has_headers,
    ) = read_first_workbook_layout(path)?;

    let mut book = umya_spreadsheet::reader::xlsx::read(path)
        .map_err(|e| format!("Could not open XLSX catalog for editing: {e:?}"))?;
    let sheet = book
        .get_sheet_mut(&0)
        .ok_or_else(|| "The XLSX catalog does not contain a worksheet.".to_string())?;
    let (mut type_idx, _, _, _) = optional_catalog_indices(&rows[first_nonempty]);
    let mut next_extra_idx = rows[first_nonempty].len();
    let header_row = start_row + first_nonempty as u32 + 1;

    if tumblr_idx.is_none()
        && rows_to_save
            .iter()
            .any(|row| !row.tumblr_handle.trim().is_empty())
    {
        if !has_headers {
            return Err(
                "Tumblr Handle cannot be added safely to a headerless XLSX catalog.".to_string(),
            );
        }
        let new_idx = next_extra_idx;
        next_extra_idx += 1;
        let column = start_col + new_idx as u32 + 1;
        sheet
            .get_cell_mut((column, header_row))
            .set_value("Tumblr Handle");
        tumblr_idx = Some(new_idx);
    }

    if type_idx.is_none()
        && rows_to_save
            .iter()
            .any(|row| !row.metadata.type_name.trim().is_empty())
    {
        if !has_headers {
            return Err("Type cannot be added safely to a headerless XLSX catalog.".to_string());
        }
        let new_idx = next_extra_idx;
        let column = start_col + new_idx as u32 + 1;
        sheet.get_cell_mut((column, header_row)).set_value("Type");
        type_idx = Some(new_idx);
    }

    let creator_col = start_col + creator_idx as u32 + 1;
    let file_col = start_col + file_idx as u32 + 1;
    let url_col = start_col + url_idx as u32 + 1;
    let tumblr_col = tumblr_idx.map(|index| start_col + index as u32 + 1);
    let type_col = type_idx.map(|index| start_col + index as u32 + 1);
    let mut next_row = start_row
        .saturating_add(rows.len() as u32)
        .saturating_add(1);
    let mut updated = 0usize;
    let mut added = 0usize;

    for row in rows_to_save {
        let target_row =
            if let Some(existing) = find_existing_xlsx_row(&rows, start_row, file_idx, row)? {
                updated += 1;
                existing
            } else {
                let new_row = next_row;
                next_row = next_row.saturating_add(1);
                added += 1;
                new_row
            };
        sheet
            .get_cell_mut((creator_col, target_row))
            .set_value(row.creator.trim());
        sheet
            .get_cell_mut((file_col, target_row))
            .set_value(row.catalog_file_name.trim());
        sheet
            .get_cell_mut((url_col, target_row))
            .set_value(row.url.trim());
        if let Some(column) = tumblr_col {
            sheet
                .get_cell_mut((column, target_row))
                .set_value(row.tumblr_handle.trim().trim_start_matches('@'));
        }
        if let Some(column) = type_col {
            sheet
                .get_cell_mut((column, target_row))
                .set_value(row.metadata.type_name.trim());
        }
    }

    let temp = unique_catalog_temp_path(path)?;
    let _temp_cleanup = RemoveTemporaryCatalog(temp.clone());
    // Fail before writing if a concurrently created staging name already exists.
    let staging_file = std::fs::OpenOptions::new()
        .write(true).create_new(true).open(&temp)
        .map_err(|e| format!("Could not create temporary XLSX catalog: {e}"))?;
    drop(staging_file);
    umya_spreadsheet::writer::xlsx::write(&book, &temp)
        .map_err(|e| format!("Could not write temporary XLSX catalog: {e:?}"))?;

    read_workbook_catalog(&temp).map_err(|e| format!("Temporary XLSX validation failed: {e}"))?;

    std::fs::rename(&temp, path)
        .map_err(|e| format!("Could not replace XLSX catalog '{}': {e}", path.display()))?;
    Ok((updated, added))
}

#[tauri::command]
pub async fn save_cc_catalog(payload: CatalogSavePayload) -> Result<CatalogSaveResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = PathBuf::from(&payload.master_file);
        if !path.is_file() {
            return Err("Master catalog file not found.".to_string());
        }
        if !is_writable_catalog(&path) {
            return Err("Only CSV and XLSX master catalogs can be edited. XLS, XLSB and ODS remain read-only.".to_string());
        }

        let rows_to_save = editable_catalog_rows(&payload.rows);
        if rows_to_save.is_empty() {
            return Err("There are no confirmed catalog rows to save.".to_string());
        }

        let backup = create_catalog_backup(&path)?;
        let result = match catalog_extension(&path).as_str() {
            "csv" => save_csv_catalog(&path, &rows_to_save),
            "xlsx" => save_xlsx_catalog(&path, &rows_to_save),
            _ => unreachable!(),
        };

        match result {
            Ok((updated, added)) => Ok(CatalogSaveResult {
                path: path.display().to_string(),
                backup_path: backup.display().to_string(),
                updated,
                added,
            }),
            Err(error) => Err(format!(
                "{error}\nThe catalog was not replaced. The backup remains available at '{}'.",
                backup.display()
            )),
        }
    })
    .await
    .map_err(|e| format!("Catalog save task failed: {e}"))?
}

fn safe_output_base(input_file: &str) -> String {
    let raw = Path::new(input_file)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "CC Links".to_string());

    let lower = raw.to_lowercase();
    let trimmed = if lower.ends_with(".sims3.backup") {
        raw[..raw.len() - ".sims3.backup".len()].to_string()
    } else if lower.ends_with(".sims3") {
        raw[..raw.len() - ".sims3".len()].to_string()
    } else {
        Path::new(&raw)
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or(raw)
    };

    let clean = trimmed
        .chars()
        .map(|ch| {
            if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                ch
            }
        })
        .collect::<String>();
    if clean.trim().is_empty() {
        "CC Links".to_string()
    } else {
        clean
    }
}

fn sorted_export_rows(rows: &[CatalogMatchRow]) -> Vec<CatalogMatchRow> {
    let mut rows = rows.to_vec();
    rows.sort_by(|a, b| {
        a.creator
            .to_lowercase()
            .cmp(&b.creator.to_lowercase())
            .then_with(|| {
                let a_name = if a.catalog_file_name.trim().is_empty() {
                    &a.detected_name
                } else {
                    &a.catalog_file_name
                };
                let b_name = if b.catalog_file_name.trim().is_empty() {
                    &b.detected_name
                } else {
                    &b.catalog_file_name
                };
                a_name.to_lowercase().cmp(&b_name.to_lowercase())
            })
    });
    rows
}

fn write_csv(path: &Path, rows: &[CatalogMatchRow]) -> Result<(), String> {
    let mut writer = WriterBuilder::new()
        .from_path(path)
        .map_err(|e| format!("Could not create CSV: {e}"))?;
    writer
        .write_record([
            "Creator",
            "File Name",
            "URL",
            "Tumblr Handle",
            "Used By",
            "Status",
        ])
        .map_err(|e| e.to_string())?;
    for row in sorted_export_rows(rows) {
        let file_name = if row.catalog_file_name.trim().is_empty() {
            row.detected_name
        } else {
            row.catalog_file_name
        };
        writer
            .write_record([
                row.creator,
                file_name,
                row.url,
                row.tumblr_handle,
                row.used_by.join("; "),
                row.status,
            ])
            .map_err(|e| e.to_string())?;
    }
    writer.flush().map_err(|e| e.to_string())
}

fn write_xlsx(path: &Path, rows: &[CatalogMatchRow]) -> Result<(), String> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    for (col, header) in [
        "Creator",
        "File Name",
        "URL",
        "Tumblr Handle",
        "Used By",
        "Status",
    ]
    .iter()
    .enumerate()
    {
        worksheet
            .write_string(0, col as u16, *header)
            .map_err(|e| e.to_string())?;
    }

    for (index, row) in sorted_export_rows(rows).iter().enumerate() {
        let line = (index + 1) as u32;
        let file_name = if row.catalog_file_name.trim().is_empty() {
            &row.detected_name
        } else {
            &row.catalog_file_name
        };
        worksheet
            .write_string(line, 0, &row.creator)
            .map_err(|e| e.to_string())?;
        worksheet
            .write_string(line, 1, file_name)
            .map_err(|e| e.to_string())?;
        worksheet
            .write_string(line, 2, &row.url)
            .map_err(|e| e.to_string())?;
        worksheet
            .write_string(line, 3, &row.tumblr_handle)
            .map_err(|e| e.to_string())?;
        worksheet
            .write_string(line, 4, row.used_by.join("; "))
            .map_err(|e| e.to_string())?;
        worksheet
            .write_string(line, 5, &row.status)
            .map_err(|e| e.to_string())?;
    }

    worksheet
        .set_column_width(0, 22)
        .map_err(|e| e.to_string())?;
    worksheet
        .set_column_width(1, 48)
        .map_err(|e| e.to_string())?;
    worksheet
        .set_column_width(2, 60)
        .map_err(|e| e.to_string())?;
    worksheet
        .set_column_width(3, 24)
        .map_err(|e| e.to_string())?;
    worksheet
        .set_column_width(4, 36)
        .map_err(|e| e.to_string())?;
    worksheet
        .set_column_width(5, 14)
        .map_err(|e| e.to_string())?;
    workbook.save(path).map_err(|e| e.to_string())
}

fn grouped_link_rows(rows: &[CatalogMatchRow]) -> BTreeMap<(String, String), Vec<String>> {
    let mut groups: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for row in sorted_export_rows(rows) {
        let file_name = if row.catalog_file_name.trim().is_empty() {
            row.detected_name.clone()
        } else {
            row.catalog_file_name.clone()
        };
        groups
            .entry((row.creator.clone(), row.url.clone()))
            .or_default()
            .push(file_name);
    }
    groups
}

fn exportable_rows_for_mode(
    rows: &[CatalogMatchRow],
    compact: bool,
) -> (Vec<CatalogMatchRow>, Vec<CatalogMatchRow>) {
    let mut valid = Vec::new();
    let mut missing = Vec::new();

    for row in sorted_export_rows(rows) {
        let usable = row.status == "matched"
            && browser_url(&row.url).is_some()
            && (!compact || !row.metadata.type_name.trim().is_empty());
        if usable {
            valid.push(row);
        } else {
            missing.push(row);
        }
    }
    (valid, missing)
}

fn compact_link_rows(rows: &[CatalogMatchRow]) -> Vec<(String, String)> {
    let mut links: BTreeMap<(String, String), (String, String)> = BTreeMap::new();
    for row in sorted_export_rows(rows) {
        let content_type = row.metadata.type_name.trim();
        let Some(url) = browser_url(&row.url) else { continue; };
        if content_type.is_empty() {
            continue;
        }
        links
            .entry((content_type.to_lowercase(), url.to_lowercase()))
            .or_insert((content_type.to_string(), url));
    }
    links.into_values().collect()
}

fn write_compact_csv(path: &Path, links: &[(String, String)]) -> Result<(), String> {
    let mut writer = WriterBuilder::new()
        .from_path(path)
        .map_err(|error| error.to_string())?;
    writer.write_record(["Type", "URL"]).map_err(|error| error.to_string())?;
    for (content_type, url) in links {
        writer.write_record([content_type, url]).map_err(|error| error.to_string())?;
    }
    writer.flush().map_err(|error| error.to_string())
}

fn write_compact_xlsx(path: &Path, links: &[(String, String)]) -> Result<(), String> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    worksheet.write_string(0, 0, "Type").map_err(|e| e.to_string())?;
    worksheet.write_string(0, 1, "URL").map_err(|e| e.to_string())?;
    for (index, (content_type, url)) in links.iter().enumerate() {
        let row = (index + 1) as u32;
        worksheet.write_string(row, 0, content_type).map_err(|e| e.to_string())?;
        worksheet.write_string(row, 1, url).map_err(|e| e.to_string())?;
    }
    worksheet.set_column_width(0, 28).map_err(|e| e.to_string())?;
    worksheet.set_column_width(1, 52).map_err(|e| e.to_string())?;
    workbook.save(path).map_err(|e| e.to_string())
}

fn write_compact_markdown(path: &Path, links: &[(String, String)]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| e.to_string())?;
    for (content_type, url) in links {
        writeln!(file, "- [{content_type}]({url})").map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_compact_mts(path: &Path, links: &[(String, String)]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| e.to_string())?;
    for (content_type, url) in links {
        writeln!(file, "[url={url}]{content_type}[/url]").map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_compact_html_text(path: &Path, links: &[(String, String)]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| e.to_string())?;
    for (content_type, url) in links {
        writeln!(file, "<a href=\"{}\">{}</a><br>", html_escape(url), html_escape(content_type))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_compact_text(path: &Path, rows: &[CatalogMatchRow]) -> Result<(), String> {
    let mut groups: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for row in rows {
        let type_name = row.metadata.type_name.trim();
        let Some(url) = browser_url(&row.url) else { continue; };
        if type_name.is_empty() { continue; }
        groups
            .entry(type_name.to_string())
            .or_default()
            .entry(url.to_ascii_lowercase())
            .or_insert(url);
    }

    let mut file = File::create(path).map_err(|error| error.to_string())?;
    for (type_name, urls) in groups {
        writeln!(file, "{type_name}").map_err(|error| error.to_string())?;
        for url in urls.into_values() {
            writeln!(file, "{url}").map_err(|error| error.to_string())?;
        }
        writeln!(file).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn write_text(path: &Path, rows: &[CatalogMatchRow]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| e.to_string())?;
    let missing = rows
        .iter()
        .filter(|row| row.url.trim().is_empty())
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        writeln!(file, "FILES NEEDING IDENTIFICATION").map_err(|e| e.to_string())?;
        for row in missing {
            writeln!(file, "- {}", row.detected_name).map_err(|e| e.to_string())?;
        }
        writeln!(file).map_err(|e| e.to_string())?;
    }

    for ((creator, url), items) in grouped_link_rows(rows) {
        writeln!(
            file,
            "{}",
            if creator.trim().is_empty() {
                "Unknown creator"
            } else {
                &creator
            }
        )
        .map_err(|e| e.to_string())?;
        for item in items {
            writeln!(file, "- {item}").map_err(|e| e.to_string())?;
        }
        if !url.trim().is_empty() {
            writeln!(file, "{url}").map_err(|e| e.to_string())?;
        }
        writeln!(file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn normalized_tumblr_mention(row: &CatalogMatchRow) -> String {
    let handle = row.tumblr_handle.trim().trim_start_matches('@');
    if !handle.is_empty() {
        format!("@{handle}")
    } else if !row.creator.trim().is_empty() {
        row.creator.trim().to_string()
    } else {
        "Unknown creator".to_string()
    }
}

fn export_item_name(row: &CatalogMatchRow) -> &str {
    if row.catalog_file_name.trim().is_empty() {
        &row.detected_name
    } else {
        &row.catalog_file_name
    }
}

fn grouped_tumblr_rows(
    rows: &[CatalogMatchRow],
) -> BTreeMap<(String, String), (String, Vec<String>)> {
    let mut groups: BTreeMap<(String, String), (String, Vec<String>)> = BTreeMap::new();
    for row in sorted_export_rows(rows) {
        let key = (row.creator.clone(), row.url.clone());
        let entry = groups
            .entry(key)
            .or_insert_with(|| (String::new(), Vec::new()));
        if entry.0.trim().is_empty() && !row.tumblr_handle.trim().is_empty() {
            entry.0 = row.tumblr_handle.clone();
        }
        entry.1.push(export_item_name(&row).to_string());
    }
    groups
}

fn write_tumblr_text(path: &Path, rows: &[CatalogMatchRow]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| e.to_string())?;
    for ((creator, url), (tumblr_handle, items)) in grouped_tumblr_rows(rows) {
        let mention = if !tumblr_handle.trim().is_empty() {
            format!("@{}", tumblr_handle.trim().trim_start_matches('@'))
        } else if !creator.trim().is_empty() {
            creator.trim().to_string()
        } else {
            "Unknown creator".to_string()
        };
        let mention = html_escape(&mention);
        for item in items {
            writeln!(file, "<b>{mention}</b> {}", html_escape(&item)).map_err(|e| e.to_string())?;
        }
        if let Some(url) = browser_url(&url) {
            writeln!(file, "<a href=\"{}\">download</a>", html_escape(&url))
                .map_err(|e| e.to_string())?;
        } else if !url.trim().is_empty() {
            writeln!(file, "{}", url.trim()).map_err(|e| e.to_string())?;
        }
        writeln!(file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_mts_text(path: &Path, rows: &[CatalogMatchRow]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| e.to_string())?;
    for ((creator, url), items) in grouped_link_rows(rows) {
        let creator = if creator.trim().is_empty() {
            "Unknown creator"
        } else {
            creator.trim()
        };
        for item in items {
            writeln!(file, "[b]{creator}[/b] {item}").map_err(|e| e.to_string())?;
        }
        if !url.trim().is_empty() {
            writeln!(file, "{}", url.trim()).map_err(|e| e.to_string())?;
        }
        writeln!(file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_simblr_text(path: &Path, rows: &[CatalogMatchRow]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| e.to_string())?;
    for ((creator, url), items) in grouped_link_rows(rows) {
        let creator = if creator.trim().is_empty() {
            "Unknown creator"
        } else {
            creator.trim()
        };
        for item in items {
            writeln!(file, "**{creator}** {item}").map_err(|e| e.to_string())?;
        }
        if !url.trim().is_empty() {
            writeln!(file, "{}", url.trim()).map_err(|e| e.to_string())?;
        }
        writeln!(file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_blogspot_text(path: &Path, rows: &[CatalogMatchRow]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| e.to_string())?;
    for ((creator, url), items) in grouped_link_rows(rows) {
        let creator = if creator.trim().is_empty() {
            "Unknown creator".to_string()
        } else {
            creator
        };

        writeln!(file, "<p>").map_err(|e| e.to_string())?;
        for item in items {
            writeln!(
                file,
                "<b>{}</b> {}<br>",
                html_escape(&creator),
                html_escape(&item)
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(url) = browser_url(&url) {
            writeln!(file, "<a href=\"{}\">download</a>", html_escape(&url))
                .map_err(|e| e.to_string())?;
        } else if !url.trim().is_empty() {
            writeln!(file, "{}", html_escape(url.trim())).map_err(|e| e.to_string())?;
        }
        writeln!(file, "</p>").map_err(|e| e.to_string())?;
        writeln!(file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_markdown(path: &Path, rows: &[CatalogMatchRow]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| e.to_string())?;
    let missing = rows
        .iter()
        .filter(|row| row.url.trim().is_empty())
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        writeln!(file, "## Missing links\n").map_err(|e| e.to_string())?;
        for row in missing {
            writeln!(file, "- {}", row.detected_name).map_err(|e| e.to_string())?;
        }
        writeln!(file).map_err(|e| e.to_string())?;
    }

    for ((creator, url), items) in grouped_link_rows(rows) {
        writeln!(
            file,
            "## {}\n",
            if creator.trim().is_empty() {
                "Unknown creator"
            } else {
                &creator
            }
        )
        .map_err(|e| e.to_string())?;
        for item in items {
            writeln!(file, "- {item}").map_err(|e| e.to_string())?;
        }
        if !url.trim().is_empty() {
            writeln!(file, "\n<{url}>").map_err(|e| e.to_string())?;
        }
        writeln!(file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn browser_url(value: &str) -> Option<String> {
    let value = value.trim();
    if value.starts_with("https://") || value.starts_with("http://") {
        Some(value.to_string())
    } else if value.to_lowercase().starts_with("www.") {
        Some(format!("https://{value}"))
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy)]
struct HtmlLabels {
    lang: &'static str,
    title: &'static str,
    page_description: &'static str,
    missing_links: &'static str,
    unknown_creator: &'static str,
    invalid_url: &'static str,
    search_placeholder: &'static str,
    empty_text: &'static str,
    footer_text: &'static str,
}

fn html_labels(language: &str) -> HtmlLabels {
    match language.trim().to_ascii_lowercase().as_str() {
        "pt" => HtmlLabels {
            lang: "pt",
            title: "Links de CC",
            page_description: "Links de conteúdo personalizado",
            missing_links: "Links ausentes",
            unknown_creator: "Criador desconhecido",
            invalid_url: "URL inválida ou incompleta",
            search_placeholder: "Pesquisar CC, criador ou site…",
            empty_text: "Nenhum link corresponde à pesquisa.",
            footer_text: "Gerado pelo Veiga's S3CC Packer",
        },
        "es" => HtmlLabels {
            lang: "es",
            title: "Enlaces de CC",
            page_description: "Enlaces de contenido personalizado",
            missing_links: "Enlaces faltantes",
            unknown_creator: "Creador desconocido",
            invalid_url: "URL no válida o incompleta",
            search_placeholder: "Buscar CC, creador o sitio…",
            empty_text: "Ningún enlace coincide con la búsqueda.",
            footer_text: "Generado por Veiga's S3CC Packer",
        },
        _ => HtmlLabels {
            lang: "en",
            title: "CC Links",
            page_description: "Custom content links",
            missing_links: "Missing links",
            unknown_creator: "Unknown creator",
            invalid_url: "invalid or incomplete URL",
            search_placeholder: "Search CC, creator or site…",
            empty_text: "No links match your search.",
            footer_text: "Generated by Veiga's S3CC Packer",
        },
    }
}

fn write_html(path: &Path, rows: &[CatalogMatchRow], language: &str) -> Result<(), String> {
    let labels = html_labels(language);
    let mut cards = String::new();

    for ((creator, url), items) in grouped_link_rows(rows) {
        if url.trim().is_empty() {
            continue;
        }
        let creator = if creator.trim().is_empty() {
            labels.unknown_creator.to_string()
        } else {
            creator
        };
        let item_text = items
            .iter()
            .map(|item| html_escape(item))
            .collect::<Vec<_>>()
            .join("<br>");
        let search = html_escape(&format!("{} {} {}", creator, items.join(" "), url));
        if let Some(href) = browser_url(&url) {
            cards.push_str(&format!(
                "<a class=\"card\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\" data-search=\"{}\"><div class=\"creator\">{}</div><div class=\"items\">{}</div><div class=\"site\">{}</div></a>",
                html_escape(&href),
                search,
                html_escape(&creator),
                item_text,
                html_escape(&url),
            ));
        } else {
            cards.push_str(&format!(
                "<div class=\"card\" data-search=\"{}\"><div class=\"creator\">{}</div><div class=\"items\">{}</div><div class=\"site\">{} — {}</div></div>",
                search,
                html_escape(&creator),
                item_text,
                html_escape(&url),
                html_escape(labels.invalid_url),
            ));
        }
    }

    let missing = rows
        .iter()
        .filter(|row| row.url.trim().is_empty())
        .collect::<Vec<_>>();
    let missing_block = if missing.is_empty() {
        String::new()
    } else {
        let items = missing
            .iter()
            .map(|row| {
                let name = html_escape(&row.detected_name);
                if row.creator.trim().is_empty() {
                    format!("<li>{name} — {}</li>", html_escape(labels.unknown_creator))
                } else {
                    format!("<li>{name}</li>")
                }
            })
            .collect::<Vec<_>>()
            .join("");
        format!(
            "<section class=\"missing\"><h2>{}</h2><ul>{}</ul></section>",
            html_escape(labels.missing_links),
            items
        )
    };

    let mut html = include_str!("../templates/cc_links_template.html").to_string();
    for (token, value) in [
        ("{{HTML_LANG}}", html_escape(labels.lang)),
        ("{{PAGE_TITLE}}", html_escape(labels.title)),
        ("{{PAGE_DESCRIPTION}}", html_escape(labels.page_description)),
        ("{{SEARCH_PLACEHOLDER}}", html_escape(labels.search_placeholder)),
        ("{{MISSING_BLOCK}}", missing_block),
        ("{{LINK_CARDS}}", cards),
        ("{{EMPTY_TEXT}}", html_escape(labels.empty_text)),
        ("{{FOOTER_TEXT}}", html_escape(labels.footer_text)),
    ] {
        html = html.replace(token, &value);
    }

    std::fs::write(path, html).map_err(|e| e.to_string())
}


fn missing_cc_status(row: &CatalogMatchRow, compact: bool) -> Option<&'static str> {
    if row.status == "missing" {
        return Some("NOT_IN_MASTER");
    }
    if row.status == "possible" {
        return Some("POSSIBLE_MATCH");
    }
    if row.url.trim().is_empty() {
        return Some("MISSING_URL");
    }
    if browser_url(&row.url).is_none() {
        return Some("INVALID_URL");
    }
    if compact && row.metadata.type_name.trim().is_empty() {
        return Some("MISSING_TYPE");
    }
    None
}

fn missing_cc_rows(
    rows: &[CatalogMatchRow],
    compact: bool,
) -> Vec<(&CatalogMatchRow, &'static str)> {
    rows.iter()
        .filter_map(|row| missing_cc_status(row, compact).map(|status| (row, status)))
        .collect()
}

fn missing_cc_value(value: &str) -> String {
    value.replace('\r', " ").replace('\n', " ").trim().to_string()
}

fn write_missing_cc_links(
    path: &Path,
    rows: &[CatalogMatchRow],
    language: &str,
    export_mode: &str,
    input_name: &str,
) -> Result<usize, String> {
    let compact = export_mode.trim().eq_ignore_ascii_case("compact");
    let missing = missing_cc_rows(rows, compact);
    if missing.is_empty() {
        return Ok(0);
    }

    let generated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs();

    let mut file = File::create(path).map_err(|error| error.to_string())?;
    writeln!(file, "VEIGAS_S3CC_MISSING_LINKS").map_err(|error| error.to_string())?;
    writeln!(file, "SCHEMA=1").map_err(|error| error.to_string())?;
    writeln!(file, "SOURCE=Veiga's S3CC Packer").map_err(|error| error.to_string())?;
    writeln!(file, "LANGUAGE={}", missing_cc_value(language)).map_err(|error| error.to_string())?;
    writeln!(file, "EXPORT_MODE={}", missing_cc_value(export_mode)).map_err(|error| error.to_string())?;
    writeln!(file, "INPUT_NAME={}", missing_cc_value(input_name)).map_err(|error| error.to_string())?;
    writeln!(file, "GENERATED_AT={generated_at}").map_err(|error| error.to_string())?;
    writeln!(file, "TOTAL={}", missing.len()).map_err(|error| error.to_string())?;

    for (row, status) in &missing {
        writeln!(file).map_err(|error| error.to_string())?;
        writeln!(file, "[ITEM]").map_err(|error| error.to_string())?;
        writeln!(file, "STATUS={status}").map_err(|error| error.to_string())?;
        writeln!(file, "FILE_NAME={}", missing_cc_value(
            if row.catalog_file_name.trim().is_empty() { &row.output_file_name } else { &row.catalog_file_name }
        )).map_err(|error| error.to_string())?;
        writeln!(file, "DETECTED_NAME={}", missing_cc_value(&row.detected_name)).map_err(|error| error.to_string())?;
        writeln!(file, "CREATOR_CONVERTER={}", missing_cc_value(&row.creator)).map_err(|error| error.to_string())?;
        writeln!(file, "TYPE={}", missing_cc_value(&row.metadata.type_name)).map_err(|error| error.to_string())?;
        writeln!(file, "URL={}", missing_cc_value(&row.url)).map_err(|error| error.to_string())?;
        writeln!(file, "USED_BY={}", missing_cc_value(&row.used_by.join("; "))).map_err(|error| error.to_string())?;
        writeln!(file, "CATALOG_ROW={}", row.catalog_row.map(|value| value.to_string()).unwrap_or_default()).map_err(|error| error.to_string())?;
        writeln!(file, "RESOURCE_TYPE={}", missing_cc_value(&row.metadata.resource_type)).map_err(|error| error.to_string())?;
        writeln!(file, "INSTANCE={}", missing_cc_value(&row.metadata.instance)).map_err(|error| error.to_string())?;
        writeln!(file, "TGI={}", missing_cc_value(&row.metadata.tgi)).map_err(|error| error.to_string())?;
    }
    Ok(missing.len())
}

#[tauri::command]
pub async fn export_cc_links(payload: CatalogExportPayload) -> Result<CatalogExportResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let format = payload.format.trim().to_ascii_lowercase();
        let extension = match format.as_str() {
            "xlsx" => "xlsx",
            "csv" => "csv",
            "md" => "md",
            "txt" | "tumblr" | "mts" | "simblr" | "blogspot" | "compact" => "txt",
            "html" => "html",
            _ => return Err("Unsupported CC Links export format.".to_string()),
        };

        let compact = payload.export_mode.trim().eq_ignore_ascii_case("compact")
            || format == "compact";
        let (export_rows, missing_rows) = exportable_rows_for_mode(&payload.rows, compact);
        let compact_links = compact.then(|| compact_link_rows(&export_rows));

        let mut path = if !payload.output_file.trim().is_empty() {
            PathBuf::from(payload.output_file.trim())
        } else {
            if payload.destination_folder.trim().is_empty() {
                return Err("Output file or destination folder not selected.".to_string());
            }
            create_dir_all(&payload.destination_folder).map_err(|e| e.to_string())?;
            let base = safe_output_base(&payload.input_file);
            let suffix = if compact { " - Compact" } else { "" };
            PathBuf::from(&payload.destination_folder)
                .join(format!("{base} - CC Links{suffix}.{extension}"))
        };

        if path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| !value.eq_ignore_ascii_case(extension))
            .unwrap_or(true)
        {
            path.set_extension(extension);
        }
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }

        if let Some(links) = compact_links.as_deref() {
            match format.as_str() {
                "xlsx" => write_compact_xlsx(&path, links)?,
                "csv" => write_compact_csv(&path, links)?,
                "txt" | "compact" => {
                    let compact_rows = export_rows.clone();
                    write_compact_text(&path, &compact_rows)?
                }
                "tumblr" | "blogspot" => write_compact_html_text(&path, links)?,
                "mts" => write_compact_mts(&path, links)?,
                "simblr" | "md" => write_compact_markdown(&path, links)?,
                "html" => write_html(&path, &export_rows, &payload.language)?,
                _ => unreachable!(),
            }
        } else {
            match format.as_str() {
                "xlsx" => write_xlsx(&path, &export_rows)?,
                "csv" => write_csv(&path, &export_rows)?,
                "md" => write_markdown(&path, &export_rows)?,
                "txt" => write_text(&path, &export_rows)?,
                "tumblr" => write_tumblr_text(&path, &export_rows)?,
                "mts" => write_mts_text(&path, &export_rows)?,
                "simblr" => write_simblr_text(&path, &export_rows)?,
                "blogspot" => write_blogspot_text(&path, &export_rows)?,
                "html" => write_html(&path, &export_rows, &payload.language)?,
                "compact" => unreachable!(),
                _ => unreachable!(),
            }
        }

        let base = safe_output_base(&payload.input_file);
        let report_path = path.parent().unwrap_or_else(|| Path::new("."))
            .join(format!("{base} - Missing CC Links.txt"));
        let export_mode = if compact { "COMPACT" } else { "STANDARD" };
        let missing_count = write_missing_cc_links(
            &report_path,
            &payload.rows,
            &payload.language,
            export_mode,
            &base,
        )?;
        let missing_path = if missing_count > 0 {
            Some(report_path.display().to_string())
        } else {
            if report_path.exists() {
                let _ = std::fs::remove_file(&report_path);
            }
            None
        };

        Ok(CatalogExportResult {
            path: path.display().to_string(),
            missing_path,
            exported_items: export_rows.len(),
            missing_items: missing_rows.len(),
        })
    })
    .await
    .map_err(|e| format!("CC Links export task failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str, output: &str, usage: Option<&str>) -> FoundPackage {
        FoundPackage {
            id: format!("id-{name}-{usage:?}"),
            name: name.to_string(),
            path: format!("C:/Mods/{output}"),
            container_path: format!("C:/Mods/{output}"),
            source_type: "mods".to_string(),
            output_mode: "copy".to_string(),
            output_rel_dir: usage.unwrap_or("Packages").to_string(),
            output_file_name: output.to_string(),
            selected_keys: vec!["0x034AEECB-0x00000000-0x0000000000000001".to_string()],
            preview_key: None,
            details: if usage.is_some() {
                "CASP | Usage: sim:1:none:false".to_string()
            } else {
                "CASP".to_string()
            },
            usage_label: usage.map(|value| value.to_string()),
            content_categories: vec!["Other CASP".to_string()],
            preserve_selected_keys: false,
        }
    }

    #[test]
    fn normalization_ignores_extensions_and_filename_punctuation() {
        assert_eq!(
            normalize_cc_name("[ArtVitalex] AV_Set-Dibella.package"),
            normalize_cc_name("ArtVitalex AV Set Dibella.sims3pack")
        );
    }

    #[test]
    fn catalog_headers_can_move_and_extra_columns_are_ignored() {
        let entries = entries_from_rows(vec![
            vec![
                "Notes".into(),
                "URL".into(),
                "Creator".into(),
                "Category".into(),
                "File Name".into(),
            ],
            vec![
                "note".into(),
                "https://example.com".into(),
                "Creator A".into(),
                "Hair".into(),
                "Hair_A.package".into(),
            ],
        ])
        .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].creator, "Creator A");
        assert_eq!(entries[0].file_name, "Hair_A.package");
    }

    #[test]
    fn catalog_without_header_keeps_the_first_data_row() {
        let entries = entries_from_rows(vec![
            vec![
                "Creator A".into(),
                "Hair_A.package".into(),
                "https://example.com/a".into(),
            ],
            vec![
                "Creator B".into(),
                "Hair_B.package".into(),
                "https://example.com/b".into(),
            ],
        ])
        .unwrap();

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].creator, "Creator A");
        assert_eq!(entries[0].file_name, "Hair_A.package");
    }

    #[test]
    fn creator_prefix_is_a_possible_match_not_an_automatic_match() {
        let target = catalog_targets(&[found(
            "[ArtVitalex] AV_Set_Dibella",
            "[ArtVitalex] AV_Set_Dibella.package",
            None,
        )])
        .remove(0);
        let entries = vec![CatalogEntry {
            creator: "ArtVitalex".into(),
            file_name: "AV_Set_Dibella".into(),
            url: "https://example.com/dibella".into(),
            tumblr_handle: "artvitalex".into(),
            metadata: CatalogMetadata::default(),
            normalized_name: normalize_cc_name("AV_Set_Dibella"),
            catalog_row: 2,
        }];

        let row = match_target(&target, &entries);
        assert_eq!(row.status, "possible");
        assert!(row.score >= POSSIBLE_MATCH_THRESHOLD);
    }

    #[test]
    fn usage_duplicates_collapse_into_one_catalog_target() {
        let mut first = found("Hair A", "Hair_A.package", Some("Packages/Sim [0001]"));
        let mut second = first.clone();
        second.id = "other-usage".to_string();
        second.output_rel_dir = "Packages/Sim [0002]".to_string();

        let targets = catalog_targets(&[first, second]);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].used_by.len(), 2);
    }

    #[test]
    fn grouped_links_share_one_creator_url_bucket() {
        let rows = vec![
            CatalogMatchRow {
                id: "1".into(),
                detected_name: "Item A".into(),
                output_file_name: "ItemA.package".into(),
                creator: "Creator".into(),
                catalog_file_name: "Item A".into(),
                url: "https://example.com/set".into(),
                tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
                catalog_row: None,
                status: "matched".into(),
                score: 1.0,
                used_by: Vec::new(),
                alternatives: Vec::new(),
            },
            CatalogMatchRow {
                id: "2".into(),
                detected_name: "Item B".into(),
                output_file_name: "ItemB.package".into(),
                creator: "Creator".into(),
                catalog_file_name: "Item B".into(),
                url: "https://example.com/set".into(),
                tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
                catalog_row: None,
                status: "matched".into(),
                score: 1.0,
                used_by: Vec::new(),
                alternatives: Vec::new(),
            },
        ];

        let grouped = grouped_link_rows(&rows);
        assert_eq!(grouped.len(), 1);
        assert_eq!(
            grouped
                .get(&("Creator".to_string(), "https://example.com/set".to_string()))
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn tumblr_handle_column_is_optional_and_detected_by_header() {
        let entries = entries_from_rows(vec![
            vec![
                "Creator".into(),
                "File Name".into(),
                "URL".into(),
                "Tumblr Handle".into(),
            ],
            vec![
                "ArtVitalex".into(),
                "Item.package".into(),
                "https://example.com".into(),
                "@artvitalex".into(),
            ],
        ])
        .unwrap();
        assert_eq!(entries[0].tumblr_handle, "artvitalex");
    }

    #[test]
    fn tumblr_export_prefers_handle_with_single_at_prefix() {
        let row = CatalogMatchRow {
            id: "1".into(),
            detected_name: "Item".into(),
            output_file_name: "Item.package".into(),
            creator: "ArtVitalex".into(),
            catalog_file_name: "Item".into(),
            url: "https://example.com".into(),
            tumblr_handle: "@artvitalex".into(),
            metadata: CatalogMetadata::default(),
            catalog_row: None,
            status: "matched".into(),
            score: 1.0,
            used_by: Vec::new(),
            alternatives: Vec::new(),
        };
        assert_eq!(normalized_tumblr_mention(&row), "@artvitalex");
    }

    #[test]
    fn shared_url_with_different_creators_stays_in_separate_groups() {
        let rows = vec![
            CatalogMatchRow {
                id: "1".into(),
                detected_name: "Item A".into(),
                output_file_name: "ItemA.package".into(),
                creator: "Creator A".into(),
                catalog_file_name: "Item A".into(),
                url: "https://example.com/shared".into(),
                tumblr_handle: String::new(),
                metadata: CatalogMetadata::default(),
                catalog_row: None,
                status: "matched".into(),
                score: 1.0,
                used_by: Vec::new(),
                alternatives: Vec::new(),
            },
            CatalogMatchRow {
                id: "2".into(),
                detected_name: "Item B".into(),
                output_file_name: "ItemB.package".into(),
                creator: "Creator B".into(),
                catalog_file_name: "Item B".into(),
                url: "https://example.com/shared".into(),
                tumblr_handle: String::new(),
                metadata: CatalogMetadata::default(),
                catalog_row: None,
                status: "matched".into(),
                score: 1.0,
                used_by: Vec::new(),
                alternatives: Vec::new(),
            },
        ];

        let grouped = grouped_link_rows(&rows);
        assert_eq!(grouped.len(), 2);
        assert!(grouped.contains_key(&(
            "Creator A".to_string(),
            "https://example.com/shared".to_string()
        )));
        assert!(grouped.contains_key(&(
            "Creator B".to_string(),
            "https://example.com/shared".to_string()
        )));
    }

    #[test]
    fn platform_text_exports_use_expected_markup_and_group_shared_urls() {
        let rows = vec![
            CatalogMatchRow {
                id: "1".into(),
                detected_name: "Item A".into(),
                output_file_name: "ItemA.package".into(),
                creator: "ArtVitalex".into(),
                catalog_file_name: "AV_Set_Item_A".into(),
                url: "https://example.com/set".into(),
                tumblr_handle: "artvitalex".into(),
            metadata: CatalogMetadata::default(),
                catalog_row: None,
                status: "matched".into(),
                score: 1.0,
                used_by: Vec::new(),
                alternatives: Vec::new(),
            },
            CatalogMatchRow {
                id: "2".into(),
                detected_name: "Item B".into(),
                output_file_name: "ItemB.package".into(),
                creator: "ArtVitalex".into(),
                catalog_file_name: "AV_Set_Item_B".into(),
                url: "https://example.com/set".into(),
                tumblr_handle: "artvitalex".into(),
            metadata: CatalogMetadata::default(),
                catalog_row: None,
                status: "matched".into(),
                score: 1.0,
                used_by: Vec::new(),
                alternatives: Vec::new(),
            },
        ];
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("veiga_cc_links_platform_{nonce}"));
        std::fs::create_dir_all(&root).unwrap();

        let tumblr = root.join("tumblr.txt");
        let mts = root.join("mts.txt");
        let simblr = root.join("simblr.txt");
        let blogspot = root.join("blogspot.txt");
        write_tumblr_text(&tumblr, &rows).unwrap();
        write_mts_text(&mts, &rows).unwrap();
        write_simblr_text(&simblr, &rows).unwrap();
        write_blogspot_text(&blogspot, &rows).unwrap();

        let tumblr_text = std::fs::read_to_string(&tumblr).unwrap();
        assert!(tumblr_text.contains("<b>@artvitalex</b> AV_Set_Item_A"));
        assert!(tumblr_text.contains("<b>@artvitalex</b> AV_Set_Item_B"));
        assert_eq!(
            tumblr_text
                .matches("<a href=\"https://example.com/set\">download</a>")
                .count(),
            1
        );

        let mts_text = std::fs::read_to_string(&mts).unwrap();
        assert!(mts_text.contains("[b]ArtVitalex[/b] AV_Set_Item_A"));
        assert_eq!(mts_text.matches("https://example.com/set").count(), 1);

        let simblr_text = std::fs::read_to_string(&simblr).unwrap();
        assert!(simblr_text.contains("**ArtVitalex** AV_Set_Item_A"));
        assert_eq!(simblr_text.matches("https://example.com/set").count(), 1);

        let blogspot_text = std::fs::read_to_string(&blogspot).unwrap();
        assert!(blogspot_text.contains("<b>ArtVitalex</b> AV_Set_Item_A<br>"));
        assert!(blogspot_text.contains("<b>ArtVitalex</b> AV_Set_Item_B<br>"));
        assert_eq!(
            blogspot_text
                .matches("<a href=\"https://example.com/set\">download</a>")
                .count(),
            1
        );
        assert_eq!(blogspot_text.matches("<p>").count(), 1);
        assert_eq!(blogspot_text.matches("</p>").count(), 1);

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn browser_url_accepts_http_and_upgrades_www_links() {
        assert_eq!(
            browser_url("www.example.com/file"),
            Some("https://www.example.com/file".to_string())
        );
        assert_eq!(
            browser_url("https://example.com/file"),
            Some("https://example.com/file".to_string())
        );
        assert_eq!(browser_url("example.com/file"), None);
    }

    #[test]
    fn html_export_uses_selected_language() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("veiga_cc_links_html_lang_{nonce}"));
        std::fs::create_dir_all(&root).unwrap();

        let rows = vec![
            CatalogMatchRow {
                id: "missing".into(),
                detected_name: "Missing Hair".into(),
                output_file_name: "Missing Hair.package".into(),
                creator: String::new(),
                catalog_file_name: "Missing Hair".into(),
                url: String::new(),
                tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
                catalog_row: None,
                status: "missing".into(),
                score: 0.0,
                used_by: Vec::new(),
                alternatives: Vec::new(),
            },
            CatalogMatchRow {
                id: "invalid".into(),
                detected_name: "Invalid URL Hair".into(),
                output_file_name: "Invalid URL Hair.package".into(),
                creator: "Creator".into(),
                catalog_file_name: "Invalid URL Hair".into(),
                url: "example.invalid/path".into(),
                tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
                catalog_row: None,
                status: "matched".into(),
                score: 1.0,
                used_by: Vec::new(),
                alternatives: Vec::new(),
            },
        ];

        for (lang, title, missing, unknown, invalid) in [
            ("en", "CC Links", "Missing links", "Unknown creator", "invalid or incomplete URL"),
            ("pt", "Links de CC", "Links ausentes", "Criador desconhecido", "URL inválida ou incompleta"),
            ("es", "Enlaces de CC", "Enlaces faltantes", "Creador desconocido", "URL no válida o incompleta"),
        ] {
            let path = root.join(format!("{lang}.html"));
            write_html(&path, &rows, lang).unwrap();
            let html = std::fs::read_to_string(&path).unwrap();
            assert!(html.contains(&format!("<html lang=\"{lang}\">")));
            assert!(html.contains(&format!("<h1>{title}</h1>")));
            assert!(html.contains(missing));
            assert!(html.contains(unknown), "language={lang}, missing unknown creator label={unknown:?}; HTML={html}");
            assert!(html.contains(invalid));
        }

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn csv_save_updates_existing_row_and_appends_new_entry() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("veiga_cc_links_save_{nonce}"));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("catalog.csv");

        std::fs::write(
            &path,
            "Creator,File Name,URL,Tumblr Handle\nOld Creator,Hair_A.package,https://old.example,\n",
        )
        .unwrap();

        let existing = CatalogMatchRow {
            id: "existing".into(),
            detected_name: "Hair A".into(),
            output_file_name: "Hair_A.package".into(),
            creator: "New Creator".into(),
            catalog_file_name: "Hair_A.package".into(),
            url: "https://new.example".into(),
            tumblr_handle: "newcreator".into(),
            metadata: CatalogMetadata::default(),
            catalog_row: Some(2),
            status: "matched".into(),
            score: 1.0,
            used_by: Vec::new(),
            alternatives: Vec::new(),
        };
        let new_entry = CatalogMatchRow {
            id: "new".into(),
            detected_name: "Shoes B".into(),
            output_file_name: "Shoes_B.package".into(),
            creator: "Shoe Creator".into(),
            catalog_file_name: "Shoes_B.package".into(),
            url: "https://shoes.example".into(),
            tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
            catalog_row: None,
            status: "matched".into(),
            score: 1.0,
            used_by: Vec::new(),
            alternatives: Vec::new(),
        };

        let (updated, added) = save_csv_catalog(&path, &[&existing, &new_entry]).unwrap();
        assert_eq!(updated, 1);
        assert_eq!(added, 1);

        let entries = read_csv_catalog(&path).unwrap();
        assert_eq!(entries.len(), 2);

        let hair = entries
            .iter()
            .find(|entry| entry.file_name == "Hair_A.package")
            .unwrap();
        assert_eq!(hair.creator, "New Creator");
        assert_eq!(hair.url, "https://new.example");
        assert_eq!(hair.tumblr_handle, "newcreator");

        let shoes = entries
            .iter()
            .find(|entry| entry.file_name == "Shoes_B.package")
            .unwrap();
        assert_eq!(shoes.creator, "Shoe Creator");
        assert_eq!(shoes.url, "https://shoes.example");

        std::fs::remove_dir_all(root).unwrap();
    }


    #[test]
    fn localized_creator_converter_headers_are_detected() {
        for headers in [
            vec!["Creator / Converter", "File Name", "URL", "Type"],
            vec!["Criador / Conversor", "Nome do Arquivo", "Link", "Tipo"],
            vec!["Creador / Convertidor", "Nombre del archivo", "Enlace", "Tipo"],
        ] {
            let headers = headers.into_iter().map(str::to_string).collect::<Vec<_>>();
            let detected = detected_catalog_indices(&headers);
            assert!(detected.is_some(), "failed to detect headers: {headers:?}");
            let (creator, file, url, _) = detected.unwrap();
            assert_eq!((creator, file, url), (0, 1, 2));
            let (type_idx, _, _, _) = optional_catalog_indices(&headers);
            assert_eq!(type_idx, Some(3));
        }
    }

    #[test]
    fn csv_save_persists_type_and_creator_converter_header() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("veiga_cc_links_type_{nonce}"));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("catalog.csv");
        std::fs::write(
            &path,
            "Creator / Converter,File Name,URL,Type\nOld,Hair.package,https://old.example,Hair\n",
        ).unwrap();

        let row = CatalogMatchRow {
            id: "1".into(),
            detected_name: "Hair".into(),
            output_file_name: "Hair.package".into(),
            creator: "New Creator".into(),
            catalog_file_name: "Hair.package".into(),
            url: "https://new.example".into(),
            tumblr_handle: String::new(),
            metadata: CatalogMetadata {
                type_name: "CAS Hair".into(),
                ..CatalogMetadata::default()
            },
            catalog_row: Some(2),
            status: "matched".into(),
            score: 1.0,
            used_by: Vec::new(),
            alternatives: Vec::new(),
        };

        save_csv_catalog(&path, &[&row]).unwrap();
        let entries = read_csv_catalog(&path).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].creator, "New Creator");
        assert_eq!(entries[0].metadata.type_name, "CAS Hair");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exact_match_is_automatic_but_ambiguous_exact_match_requires_confirmation() {
        let target = catalog_targets(&[found("Hair A", "Hair_A.package", None)]).remove(0);
        let one = vec![CatalogEntry {
            creator: "Creator A".into(),
            file_name: "Hair A".into(),
            url: "https://example.com/a".into(),
            tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
            normalized_name: normalize_cc_name("Hair A"),
            catalog_row: 2,
        }];
        assert_eq!(match_target(&target, &one).status, "matched");

        let two = vec![
            one[0].clone(),
            CatalogEntry {
                creator: "Creator B".into(),
                file_name: "Hair_A.package".into(),
                url: "https://example.com/b".into(),
                tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
                normalized_name: normalize_cc_name("Hair_A.package"),
                catalog_row: 3,
            },
        ];
        let row = match_target(&target, &two);
        assert_eq!(row.status, "possible");
        assert_eq!(row.alternatives.len(), 2);
    }
    #[test]
    fn catalog_row_reordering_never_overwrites_another_item() {
        let rows = vec![
            vec!["Creator".into(), "File Name".into(), "URL".into()],
            vec!["Other".into(), "Other.package".into(), "https://other".into()],
            vec!["A".into(), "Hair_A.package".into(), "https://hair".into()],
        ];
        let mut edited = CatalogMatchRow {
            id: "hair-a".into(),
            detected_name: "Hair A".into(),
            output_file_name: "Hair_A.package".into(),
            creator: "New Creator".into(),
            catalog_file_name: "Hair_A.package".into(),
            url: "https://new".into(),
            tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
            catalog_row: Some(2), // originally row 2, but moved to row 3
            status: "matched".into(),
            score: 1.0,
            used_by: Vec::new(),
            alternatives: Vec::new(),
        };
        assert_eq!(find_existing_csv_row(&rows, 1, &edited).unwrap(), Some(2));
        assert_eq!(find_existing_xlsx_row(&rows[1..], 1, 1, &edited).unwrap(), Some(3));

        edited.catalog_file_name = "Removed.package".into();
        assert!(find_existing_csv_row(&rows, 1, &edited)
            .unwrap_err().contains("Reload the catalog"));
        edited.catalog_row = None;
        assert_eq!(find_existing_csv_row(&rows, 1, &edited).unwrap(), None);
    }

    #[test]
    fn duplicate_catalog_names_fail_closed_instead_of_guessing_a_row() {
        let rows = vec![
            vec!["A".into(), "Hair_A.package".into(), "https://a".into()],
            vec!["B".into(), "Hair_A.package".into(), "https://b".into()],
        ];
        let edited = CatalogMatchRow {
            id: "hair-a".into(),
            detected_name: "Hair A".into(),
            output_file_name: "Hair_A.package".into(),
            creator: "Creator".into(),
            catalog_file_name: "Hair_A.package".into(),
            url: "https://new".into(),
            tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
            catalog_row: Some(2),
            status: "matched".into(),
            score: 1.0,
            used_by: Vec::new(),
            alternatives: Vec::new(),
        };
        assert!(find_existing_csv_row(&rows, 1, &edited)
            .unwrap_err().contains("Ambiguous catalog"));
        assert!(find_existing_xlsx_row(&rows, 0, 1, &edited)
            .unwrap_err().contains("Ambiguous catalog"));
    }

    #[test]
    fn csv_save_reconciles_stale_catalog_row_without_overwriting_new_row() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("veiga_cc_links_stale_{nonce}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("master.csv");
        std::fs::write(&path, "Creator,File Name,URL\nOther,Other.package,https://other\nOld,Hair_A.package,https://old\n").unwrap();
        let row = CatalogMatchRow {
            id: "hair-a".into(),
            detected_name: "Hair A".into(),
            output_file_name: "Hair_A.package".into(),
            creator: "Updated".into(),
            catalog_file_name: "Hair_A.package".into(),
            url: "https://updated".into(),
            tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
            catalog_row: Some(2),
            status: "matched".into(),
            score: 1.0,
            used_by: Vec::new(),
            alternatives: Vec::new(),
        };
        let (updated, added) = save_csv_catalog(&path, &[&row]).unwrap();
        assert_eq!((updated, added), (1, 0));
        let entries = read_csv_catalog(&path).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].file_name, "Other.package");
        assert_eq!(entries[0].creator, "Other");
        assert_eq!(entries[1].creator, "Updated");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn xlsx_save_reconciles_reordered_catalog_row_without_corrupting_another_entry() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("veiga_cc_links_xlsx_stale_{nonce}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("master.xlsx");
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        for (col, value) in ["Creator", "File Name", "URL"].iter().enumerate() {
            sheet.write_string(0, col as u16, *value).unwrap();
        }
        for (line, values) in [
            ["Other", "Other.package", "https://other"],
            ["Old", "Hair_A.package", "https://old"],
        ].iter().enumerate() {
            for (col, value) in values.iter().enumerate() {
                sheet.write_string((line + 1) as u32, col as u16, *value).unwrap();
            }
        }
        workbook.save(&path).unwrap();

        let row = CatalogMatchRow {
            id: "hair".into(),
            detected_name: "Hair A".into(),
            output_file_name: "Hair_A.package".into(),
            creator: "Updated".into(),
            catalog_file_name: "Hair_A.package".into(),
            url: "https://updated".into(),
            tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
            catalog_row: Some(2), // stale: another item now occupies this row
            status: "matched".into(),
            score: 1.0,
            used_by: Vec::new(),
            alternatives: Vec::new(),
        };
        assert_eq!(save_xlsx_catalog(&path, &[&row]).unwrap(), (1, 0));
        let entries = read_workbook_catalog(&path).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].creator, "Other");
        assert_eq!(entries[0].file_name, "Other.package");
        assert_eq!(entries[1].creator, "Updated");
        assert_eq!(entries[1].url, "https://updated");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stage7_delimiter_detection_ignores_titles_and_quoted_separators() {
        for (sample, delimiter) in [
            ("My catalog\nSome notes\nCreator,File Name,URL\nA,Skin.package,https://example.org/a\n", b','),
            ("My catalog\nSome notes\nCreator;File Name;URL\nA;Skin.package;https://example.org/a\n", b';'),
            ("My catalog\nSome notes\nCreator\tFile Name\tURL\nA\tSkin.package\thttps://example.org/a\n", b'\t'),
            ("Creator,File Name,URL\nA,\"Skin, With Comma.package\",https://a\n", b','),
            ("A;Skin.package;https://a\nB;Hair.package;https://b\n", b';')
        ] {
            assert_eq!(detect_csv_delimiter_from_bytes(sample.as_bytes()), delimiter, "{sample}");
        }
    }

    #[test]
    fn stage7_csv_catalog_reads_header_below_title_and_preserves_other_rows_on_save() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("veiga_beta2_csv_preamble_{nonce}"));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("preamble.csv");
        std::fs::write(&path, concat!(
            "My personal CC catalog\n",
            "Notes: do not modify the title\n",
            "Creator,File Name,URL\n",
            "Other,Other.package,https://other\n",
            "Before,Skin.package,https://old\n"
        )).unwrap();
        let entries = read_csv_catalog(&path).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].catalog_row, 4);
        assert_eq!(entries[1].catalog_row, 5);
        let mut edit = stage5_confirmed_row("Skin.package");
        edit.catalog_row = Some(3); // stale hint: match by unique filename
        assert_eq!(save_csv_catalog(&path, &[&edit]).unwrap(), (1, 0));
        let after = read_csv_catalog(&path).unwrap();
        assert_eq!(after.len(), 2);
        assert_eq!(after[0].creator, "Other");
        assert_eq!(after[1].creator, "Replacement");
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("My personal CC catalog"));
        assert!(saved.contains("Notes: do not modify the title"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stage7_xlsx_catalog_reads_header_below_notes_and_updates_only_matching_item() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("veiga_beta2_xlsx_preamble_{nonce}"));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("preamble.xlsx");
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet.write_string(0, 0, "Personal catalog").unwrap();
        sheet.write_string(1, 0, "Notes - preserve this").unwrap();
        for (col, value) in ["Creator", "File Name", "URL"].iter().enumerate() {
            sheet.write_string(3, col as u16, *value).unwrap();
        }
        for (line, fields) in [
            ["Original", "Other.package", "https://other"],
            ["Old", "Skin.package", "https://old"],
        ].iter().enumerate() {
            for (col, value) in fields.iter().enumerate() {
                sheet.write_string((line + 4) as u32, col as u16, *value).unwrap();
            }
        }
        workbook.save(&path).unwrap();
        let before = read_workbook_catalog(&path).unwrap();
        assert_eq!(before.len(), 2);
        assert_eq!(before[0].catalog_row, 5);
        assert_eq!(before[1].catalog_row, 6);
        let mut edit = stage5_confirmed_row("Skin.package");
        edit.catalog_row = Some(5); // previous position can be stale
        assert_eq!(save_xlsx_catalog(&path, &[&edit]).unwrap(), (1, 0));
        let after = read_workbook_catalog(&path).unwrap();
        assert_eq!(after.len(), 2);
        assert_eq!(after[0].creator, "Original");
        assert_eq!(after[0].url, "https://other");
        assert_eq!(after[1].creator, "Replacement");
        assert_eq!(after[1].url, "https://updated.example");
        let mut book = open_workbook_auto(&path).unwrap();
        let range = book.worksheet_range_at(0).unwrap().unwrap();
        assert_eq!(range.get_value((0, 0)).unwrap().to_string(), "Personal catalog");
        assert_eq!(range.get_value((1, 0)).unwrap().to_string(), "Notes - preserve this");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stage7_repeated_backup_creation_never_overwrites_previous_backup() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("veiga_beta2_backup_{nonce}"));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("master.csv");
        std::fs::write(&path, b"FIRST").unwrap();
        let first = create_catalog_backup(&path).unwrap();
        std::fs::write(&path, b"SECOND").unwrap();
        let second = create_catalog_backup(&path).unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read(&first).unwrap(), b"FIRST");
        assert_eq!(std::fs::read(&second).unwrap(), b"SECOND");
        assert_eq!(std::fs::read(&path).unwrap(), b"SECOND");
        std::fs::remove_dir_all(root).unwrap();
    }

    fn stage5_confirmed_row(name: &str) -> CatalogMatchRow {
        CatalogMatchRow {
            id: "stage5".into(),
            detected_name: name.into(),
            output_file_name: name.into(),
            creator: "Replacement".into(),
            catalog_file_name: name.into(),
            url: "https://updated.example".into(),
            tumblr_handle: String::new(),
            metadata: CatalogMetadata::default(),
            catalog_row: Some(2),
            status: "matched".into(),
            score: 1.0,
            used_by: Vec::new(),
            alternatives: Vec::new(),
        }
    }

    #[test]
    fn stage5_csv_refuses_ambiguous_edit_without_changing_original_bytes() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("veiga_stage5_csv_{nonce}"));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("catálogo.csv");
        let original = b"Creator,File Name,URL\nA,Skin.package,https://a\nB,Skin.package,https://b\n";
        std::fs::write(&path, original).unwrap();
        let row = stage5_confirmed_row("Skin.package");
        let err = save_csv_catalog(&path, &[&row]).unwrap_err();
        assert!(err.contains("Ambiguous catalog"), "{err}");
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(!std::fs::read_dir(&root).unwrap().filter_map(Result::ok)
            .any(|entry| entry.file_name().to_string_lossy().contains("veiga-tmp")));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stage5_xlsx_refuses_ambiguous_edit_without_changing_original_bytes() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("veiga_stage5_xlsx_{nonce}"));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("catalog.xlsx");
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        for (col, value) in ["Creator", "File Name", "URL"].iter().enumerate() {
            sheet.write_string(0, col as u16, *value).unwrap();
        }
        for (i, values) in [
            ["A", "Skin.package", "https://a"],
            ["B", "Skin.package", "https://b"],
        ].iter().enumerate() {
            for (col, value) in values.iter().enumerate() {
                sheet.write_string((i + 1) as u32, col as u16, *value).unwrap();
            }
        }
        workbook.save(&path).unwrap();
        let original = std::fs::read(&path).unwrap();
        let row = stage5_confirmed_row("Skin.package");
        let err = save_xlsx_catalog(&path, &[&row]).unwrap_err();
        assert!(err.contains("Ambiguous catalog"), "{err}");
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(!std::fs::read_dir(&root).unwrap().filter_map(Result::ok)
            .any(|entry| entry.file_name().to_string_lossy().contains("veiga-tmp")));
        std::fs::remove_dir_all(root).unwrap();
    }

}
