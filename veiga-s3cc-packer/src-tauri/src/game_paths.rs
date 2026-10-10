//! Shared The Sims 3 user-data directory discovery.
//! Keep all gameplay, package and thumbnail parsing in the existing stable modules.
use std::env;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

fn is_name(path: &Path, wanted: &str) -> bool {
    path.file_name()
        .map(|name| name.to_string_lossy().eq_ignore_ascii_case(wanted))
        .unwrap_or(false)
}

/// A previously selected Mods/Packages folder, SavedSims .sim or Saves .sims3
/// directory can reliably identify the containing The Sims 3 user-data root.
fn root_from_hint(hint: &Path) -> Option<PathBuf> {
    for parent in hint.ancestors() {
        if is_name(parent, "The Sims 3")
            && parent.parent().is_some_and(|p| is_name(p, "Electronic Arts"))
        {
            return Some(parent.to_path_buf());
        }
    }
    None
}

fn candidate_roots(documents: Option<PathBuf>, hint: Option<&str>) -> Vec<PathBuf> {
    let mut roots = Vec::<PathBuf>::new();
    let mut add = |path: PathBuf| {
        if !roots.contains(&path) {
            roots.push(path);
        }
    };
    if let Some(hint) = hint.filter(|value| !value.trim().is_empty()) {
        let path = PathBuf::from(hint);
        if let Some(root) = root_from_hint(&path) {
            add(root);
        }
        add(path.join("Electronic Arts").join("The Sims 3"));
    }
    let mut documents_candidates = Vec::<PathBuf>::new();
    if let Some(path) = documents {
        documents_candidates.push(path);
    }
    if let Some(path) = env::var_os("XDG_DOCUMENTS_DIR") {
        documents_candidates.push(PathBuf::from(path));
    }
    for variable in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial", "USERPROFILE", "HOME"] {
        if let Some(root) = env::var_os(variable) {
            let home = PathBuf::from(root);
            documents_candidates.push(home.join("Documents"));
            documents_candidates.push(home.join("Documentos"));
        }
    }
    for documents in documents_candidates {
        add(documents.join("Electronic Arts").join("The Sims 3"));
        // The caller may have supplied the Sims 3 root as its Documents value.
        if is_name(&documents, "The Sims 3") {
            add(documents);
        }
    }
    roots
}

fn score_root(path: &Path) -> usize {
    if !path.is_dir() {
        return 0;
    }
    // A Sims 3 data folder may have only one of these directories initially.
    ["SavedSims", "Library", "Saves", "Mods", "Downloads", "DCCache", "DCBackup"]
        .iter()
        .filter(|part| path.join(part).is_dir())
        .count()
}

/// Prefer an explicit valid hint. Otherwise use the root with the most actual
/// Sims 3 user-data directories; do not silently display an empty library for
/// an invented Documents path.
fn choose_root(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter()
        .enumerate()
        .filter_map(|(index, path)| {
            let score = score_root(path);
            (score > 0).then_some((score, index, path))
        })
        .max_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)))
        .map(|(_, _, path)| path.clone())
}

pub fn resolve_root(app: &AppHandle, hint: Option<&str>) -> Result<PathBuf, String> {
    // A manually chosen game profile or Mods directory is authoritative.
    if let Some(chosen) = hint
        .filter(|value| !value.trim().is_empty())
        .and_then(|value| root_from_hint(Path::new(value)))
        .filter(|root| score_root(root) > 0)
    {
        return Ok(chosen);
    }
    let documents = app.path().document_dir().ok();
    let candidates = candidate_roots(documents, hint);
    choose_root(&candidates).ok_or_else(|| {
        format!(
            "SIMS3_ROOT_NOT_FOUND: Could not locate The Sims 3 user-data folder (SavedSims, Library, Saves). Checked {} locations. Choose the 'The Sims 3' folder or select your Mods folder in Standard.",
            candidates.len()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture(name: &str) -> PathBuf {
        let path = env::temp_dir().join(format!("packer-sims3-roots-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        path
    }

    #[test]
    fn selected_sim_and_mods_package_paths_resolve_to_same_root() {
        let root = PathBuf::from("Users").join("A").join("Documents").join("Electronic Arts").join("The Sims 3");
        assert_eq!(root_from_hint(&root.join("SavedSims").join("A.sim")), Some(root.clone()));
        assert_eq!(root_from_hint(&root.join("Mods").join("Packages").join("Hair.package")), Some(root));
    }

    #[test]
    fn one_drive_fallback_and_priority_use_existing_directories() {
        let parent = fixture("onedrive");
        let old = parent.join("old").join("Electronic Arts").join("The Sims 3");
        let newer = parent.join("OneDrive").join("Documents").join("Electronic Arts").join("The Sims 3");
        fs::create_dir_all(old.join("Library")).unwrap();
        fs::create_dir_all(newer.join("Saves")).unwrap();
        fs::create_dir_all(newer.join("SavedSims")).unwrap();
        assert_eq!(choose_root(&[old, newer.clone()]), Some(newer));
        fs::remove_dir_all(parent).unwrap();
    }

    #[test]
    fn nonexistent_game_root_does_not_look_like_an_empty_library() {
        let parent = fixture("not-found");
        assert!(choose_root(&[parent]).is_none());
    }
}
