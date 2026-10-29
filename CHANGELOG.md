# Changelog — Veiga's S3CC Packer

## [3.1.0 Beta 2] — Unreleased

**Development branch:** `beta/v3.1.0-beta2` · **Baseline:** official 3.1.0 Beta 1 from `main` (2026-10-29).

### Added
- Seven targeted Rust regression tests for stale/ambiguous CSV and XLSX row references, real XLSX editing, ZIP failure cleanup, successful ZIP contents and preservation of existing archives.

### Improved / Fixed
- **CC Links:** prevent accidental updates of another catalog entry when the CSV/XLSX file has been reordered after matching. Resolve the intended row by a unique normalized file name; abort with a clear error if the entry disappeared or multiple rows are ambiguous.
- **CC Links:** stage CSV/XLSX changes in a uniquely named temporary file with the correct extension, validate the result and replace the original using a same-directory rename; keep the original and its backup if any step fails.
- **CC Links:** stop claiming a backup was successfully restored without verifying the operation. A failed edit now reports that the catalog was not replaced and where the backup is stored.
- **ZIP export:** treat directory traversal failures as errors instead of quietly omitting packages.
- **ZIP export:** stream contents into a staged ZIP, then finalize it only after successful writing. Automatically remove failed ZIP files and staging directories, and use unique temporary folder names to reduce conflicts.
- **ZIP export:** refuse to overwrite an existing ZIP rather than truncating it before a successful replacement is available.

### Fixed — DBPF integrity and regression coverage (Stage 5)
- **Corrupted packages:** the shared DBPF parser now rejects truncated headers, out-of-range index offsets and invalid resource ranges with a normal error instead of panicking. This prevents a malformed Library file from interrupting the entire scan.
- **Library:** added on-disk synthetic DBPF tests for SavedSims and lot packages with Unicode names, alongside corrupt files that must not be presented as valid items.
- **Save Game:** added an on-disk `Meta.data` DBPF test that checks Unicode household metadata and safe fallback for missing/corrupt backup metadata.
- **CC Links:** added CSV and XLSX regression tests proving ambiguous catalog edits leave the original file byte-for-byte unchanged and do not leave temporary files.
- **ZIP:** added a nested, accented-path archive roundtrip verifying both package count and exact byte contents.
- **CI:** introduced a Windows Stage 5 workflow requiring the full Rust workspace, frontend suite, the five new on-disk fixture tests and two DBPF boundary tests. Generated fixtures do not contain third-party CC or personal saves.

### Improved — portable builds and validation (Stage 6)
- Split eight-target development CI into **seven native-runner builds** plus an independent **Linux i686** build, avoiding incompatible multiarch WebKitGTK development packages on Ubuntu 22.04.
- Successfully built the previously blocked **Linux x86** Tauri executable via Ubuntu 24.04 cross-compilation and verified an actual `ELF 32-bit Intel 80386` binary and its SHA-256 hash. This is a newly verified **build target**, not a new user-facing Packer feature.
- Added build/commit identification and SHA-256 manifests to the seven conventional portable artifacts; Linux i686 retains mandatory ELF32 verification and a checksum.
- Updated frontend identity regression tests to account for **7 + 1 targets** across the two workflows. **All eight CI jobs and artifact uploads passed** ([7-target matrix](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40901887521), [Linux i686](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40902542706)). Independently inspected all eight ZIPs for CRC, correct executable and metadata, SHA-256 integrity, commit identity and PE/ELF/Mach-O machine architecture. These are build/artifact checks only; manual runtime tests remain release blockers.
- Documented the complete artifact IDs and executable SHA-256 manifest in [Stage 6 report](RELATORIO_BETA2_ETAPA6.md). Linux i686 was built from a later workflow-only commit with the same application code as the other seven targets.

### Improved — functional QA and release readiness (Stage 7, in progress)
- Added a pre-release runtime smoke workflow that downloads already-built, hash-verified artifacts and launches the actual Tauri executable on Windows x64, Linux x64 and Linux i686 multiarch. All three jobs passed in [runtime smoke run #40910217778](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40910217778); Linux screenshots and window/process evidence are archived.
- Corrected literal `\\n` sequences in Unix `BUILD_INFO.txt` generation to real line breaks, detected while checking the Linux x64 artifact. A fresh seven-target build matrix is under validation; old artifacts remain valid binaries but have poorly formatted build metadata.
- Added [Stage 7 functional QA plan](QA_BETA2_ETAPA7.md), distinguishing CI compile, binary integrity, virtual-display launches and still-pending real-file/hardware acceptance. No release is authorized by GUI launch alone.

### Fixed — file-scan diagnostics (Stage 7, automated CI approved)
- **Standard:** collect non-fatal errors for unreadable/corrupt packages in Mods, DCBackup, DCCache and Sims3Pack payloads, plus directory traversal failures. Preserve valid matching CC when other source files fail.
- **Library:** return per-file DBPF/IO failures, including the source path and reason, instead of silently discarding invalid entries; preserve valid Sims/lots.
- **UI:** expandable PT/EN/ES warning details with total checked/failed files and a bounded list of affected paths and reasons (up to 200 entries, plus omitted count).
- **Regression coverage:** added on-disk tests for valid + broken package mixtures, bad embedded Sims3Pack resources and bounded diagnostics. **Full Rust regression passed**; real-file QA remains a prerelease requirement.

### Fixed — CC Links and ZIP integrity (Stage 7)
- **CC Links:** detect CSV/TSV/semicolon delimiters from parsed table rows even when title and note lines precede the header, including quoted separators.
- **CC Links CSV/XLSX:** locate the real recognized header after introductory text; preserve absolute spreadsheet row positions, previously existing rows and headerless catalog behavior.
- **CC Links backups:** use exclusively created, distinct backup filenames with a fully synced copy to prevent an earlier backup being overwritten by a rapid or concurrent save; remove incomplete backup copies on failure.
- **ZIP:** added deterministic mid-stream fault-injection coverage for partial-file cleanup, original package preservation, and successful retry.
- **Regression suite:** [Stage 7 integrity checks passed](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40919456074), including seven named Stage 7 cases alongside full Rust workspace tests. These synthetic tests do not replace QA with real TS3 content or hardware/permission/disk-full tests.

### Improved — interface and accessibility (Stage 4)
- Main Standard / Library / Save Game tabs and the four Library category tabs now expose correct selected state, roles, and keyboard tab order in the initial HTML, before asynchronous JavaScript initialization.
- Keyboard navigation returns focus to the actual selected tab if an active verification or export blocks a requested tab change.
- When window width is limited, the main tab strip scrolls horizontally without overlapping the Language or Theme controls; longer translated tab labels remain intact.
- The joined-edge WinUI 3 content pane retains its canonical 8px upper-left corner and 0px at joined edges across all three main views.
- Added Node geometry/accessibility regression tests and a separate Chromium visual-smoke workflow that checks responsive pages, focus behavior and the existing themes. Browser screenshots are uploaded to the CI run for visual review.

### Changed — development setup only
- Created the new Beta 2 development line from the full-featured Beta 1, with versioned window titles, branch documentation and artifact labels.
- Preserved the previous contents of `beta/v3.1.0-beta2` in `archive/v3.1.0-beta2-full-pre-rebase-20261029`.
- Kept the eight portable target definitions for manual development builds; disabled release publishing for this stage.

### Removed
- No application features or supported file formats have been removed.

### Known outstanding issues
- Library and Standard scans still need per-file diagnostics for unreadable or corrupted inputs; affected packages can currently be skipped without a clear itemized warning.
- Full-application smoke tests with real CSV/XLSX catalogs, merged CC and interrupted ZIP writes remain necessary; automated Rust/Node checks alone are insufficient.
- Linux x86 (i686) now has a verified ELF32 build and SHA-256-checked ZIP; **launching/running it on a real 32-bit Linux installation is still untested**. Beta 1 shipped seven of eight planned architectures.
- Manual tests on real The Sims 3 packages, merged CC, Library files and saves are required before the Beta 2 prerelease. The Windows, Linux and macOS executables also require functional launch/UI smoke testing beyond CI build success.

---

## [3.1.0 Beta 1] — 2026-10-27

**Official prerelease:** [app-v3.1.0-beta1](https://github.com/MrDavidVeiga/S3CC-Packer/releases/tag/app-v3.1.0-beta1) · **Source:** `main`

### Comparison baseline

This entry lists **differences only**, using the previous full-featured `release/v3.2.0` and `release/v3.3.0`–`release/v3.7.0` branches as the primary baseline. The former Standard-only Beta 1 is a **separate comparison**, not the source of claims about new functionality in the full-featured branch.

### Added — compared with the previous full-featured branches

- An official, versioned **3.1.0 Beta 1 prerelease** built from `main`, identified by `app-v3.1.0-beta1`.
- Release-specific CI verification for version consistency, Windows x64 build/tests, and portable artifact publishing, including **SHA-256 checksums** and explicit checks for the seven architectures included in this release.
- Dedicated beta identity tests and version/release documentation.

**No new application features were introduced relative to the earlier full-featured 3.2.0–3.7.0 code.** In particular, Standard, Library, Save Game, CC Links, merged-CC extraction and the Fluent/WinUI 3 interface were already present in that implementation.

### Changed / improved — release and distribution

- Promoted the previous **full-featured 3.1.0 Beta 2** implementation to the **official 3.1.0 Beta 1**. Synchronized the application/window title, npm/Rust/Tauri release metadata, branch convention, artifact names and prerelease tag, without changing the application's existing full-featured behavior.
- Made the complete implementation the source of `main`, keeping the old branches available as historical references.
- Published **seven verified CI build artifacts**: Windows x64, x86 and ARM64; Linux x64 and ARM64; macOS Intel and Apple Silicon. Each downloadable ZIP is covered by `SHA256SUMS.txt`.
- Kept the release marked as a **prerelease** rather than presenting automated compilation as proof of complete manual compatibility.

### Removed / deprecated

- **Retired the Standard-only Beta 1 as the current distribution**, preserving its source in `archive/v3.1.0-beta1-standard-20261027`. Its Standard-only navigation restriction is not part of this full-featured release.
- **No end-user modules or processing features were removed** relative to the prior full-featured 3.2.0–3.7.0 branches.
- **Linux x86 (i686) is not shipped:** the planned eighth target failed because the required 32-bit Linux GUI dependencies could not be provided in the CI environment. This is a missing build, **not** a claim that Linux x86 support was successfully tested or deliberately removed from the source.

### What becomes available compared with the archived Standard-only Beta 1

- **Library**, **Save Game** and the complete **CC Links** workflows are available alongside Standard.
- The complete branch's Library/Save Game analysis, catalog/export tooling and Fluent/WinUI 3 shell replace the Standard-only edition's limited interface.

These capabilities **are inherited from the former full-featured Beta 2 / 3.2.0–3.7.0 implementation**; they are **not new features created for this release**.

### Validation note

CI checks and published checksums confirm the automated build and artifact checks described above. Manual testing on each OS, with real The Sims 3 packages, merged CC and save files, is still recommended.

---

**Historical sources:** [v3.2.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.2.0) · [v3.3.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.3.0) · [v3.4.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.4.0) · [v3.5.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.5.0) · [v3.6.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.6.0) · [v3.7.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.7.0) · [archived Standard Beta 1](https://github.com/MrDavidVeiga/S3CC-Packer/tree/archive/v3.1.0-beta1-standard-20261027)
