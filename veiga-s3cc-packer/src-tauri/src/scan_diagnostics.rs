//! Non-fatal diagnostics for file scans. Never collect package contents or user data.
use std::path::Path;
use serde::Serialize;

const MAX_REPORTED_ISSUES: usize = 200;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanIssue {
    pub source: String,
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanDiagnostics {
    pub scanned_files: usize,
    pub failed_files: usize,
    pub issues: Vec<ScanIssue>,
    pub omitted_issues: usize,
}

impl ScanDiagnostics {
    pub fn scanned(&mut self) {
        self.scanned_files += 1;
    }

    pub fn error(&mut self, source: &str, path: &Path, reason: impl AsRef<str>) {
        self.failed_files += 1;
        if self.issues.len() < MAX_REPORTED_ISSUES {
            self.issues.push(ScanIssue {
                source: source.to_owned(),
                path: path.display().to_string(),
                reason: reason.as_ref().to_owned(),
            });
        } else {
            self.omitted_issues += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_errors_are_counted_and_bounded_without_reading_user_files() {
        let mut diagnostics = ScanDiagnostics::default();
        diagnostics.scanned();
        diagnostics.scanned();
        for _ in 0..205 {
            diagnostics.error("mods", Path::new("Test/Corrupted.package"), "Invalid DBPF header");
        }
        assert_eq!(diagnostics.scanned_files, 2);
        assert_eq!(diagnostics.failed_files, 205);
        assert_eq!(diagnostics.issues.len(), 200);
        assert_eq!(diagnostics.omitted_issues, 5);
        let serialized = serde_json::to_value(&diagnostics).unwrap();
        assert_eq!(serialized["scannedFiles"], 2);
        assert_eq!(serialized["failedFiles"], 205);
        assert_eq!(serialized["issues"][0]["source"], "mods");
    }
}
