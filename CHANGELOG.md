# Changelog

## [3.2.0] - Unreleased

### Features
- Consolidated the current Standard, Library, and Save Game workflows into the v3.2.0 application line.
- Added Library browsing for Sim, Household, Household + Lot, and Lot content, with thumbnails, readable metadata, and CC analysis.
- Added Save Game CC analysis with usage provenance and readable Sim/Household/Lot context.
- Added automatic CC source handling for supported Mods, Downloads, DCBackup, and DCCache content.
- Added CC Links catalog matching and export support with XLSX, CSV, TXT, Tumblr, MTS, Simblr.cc, Blogspot, Markdown, and HTML outputs.
- Added Standard and Compact CC Links export modes. Compact mode groups valid catalog entries by Type + URL.
- Added automatic structured `Missing CC Links.txt` reports for unresolved, possible, missing-URL, invalid-URL, and missing-Type entries, designed for later import by Veiga's S3CC Manager.

### Core extraction
- Synchronized merged-package dependency discovery with the S3CC Splitter for SkinTone/TONE resources.
- Fixed merged skin extraction so a Sim's selected TONE brings its related skin resources instead of producing a package containing only the TONE anchor.
- Ported the Splitter's normalized resource-family naming logic while preserving original technical `_KEY` names in rebuilt packages.
- Added Merge Manifest anchor fallback for modern Splitter merges whose per-source `_KEY` metadata is not stored as ordinary merged resources.
- Added PTRN/Pattern to automatic logical CC matching so custom patterns directly referenced by Sim/Household/Save inputs are not skipped.
- Kept CASP, FACE/sliders, OBJD objects, and the VPXY/MODL/MLOD/GEOM/TXTC/XML/BBLN dependency chains aligned with the Splitter extraction logic.

### CC Links
- Reworked CC Links export into a format-first workflow: choose the output format, choose Standard or Compact, then use a single Export Links button.
- Added localized hover help explaining Standard versus Compact behavior.
- Exported publishable lists now contain only confirmed entries with valid web links; possible or unresolved matches are separated into the Missing CC Links report.
- Added a pre-export integrity summary showing CCs with confirmed valid links versus pending CCs.
- Replaced the basic HTML output with the responsive multilingual CC Links template, including search, visible-link count, site cards, URL deduplication, and localized footer credit.
- Added explicit Save As behavior for CC Links and a dedicated remembered folder for the last successfully saved CC Links list.
- Added optional `Type` column support in the master catalog for Compact exports while keeping older catalogs compatible with Standard mode.

### UI
- Replaced the Standard sidebar text title with the transparent, version-neutral S3CC Packer logo.
- Fixed the sidebar logo asset path for packaged Tauri builds.
- Switched the sidebar logo to the same Vite-imported asset mechanism used by the working button icons, so the bundled WebView receives the generated asset URL instead of resolving a literal file path.
- Replaced the corrupted sidebar-logo PNG with a validated source rebuilt from the original uploaded artwork, with only the old version label removed.
- Embedded the sidebar logo as a tested PNG data URI so packaged builds no longer depend on binary asset-path resolution.
- Renamed Clear to Clear List / Limpar Lista / Limpiar lista.
- Fixed the Library/Save Game CC-results list height in non-maximized windows so the list scrolls inside its panel instead of extending past the viewport.
- Removed the Library preview sidebar's active-click shift when pressing Analyze CCs.
- Kept Library and Save Game scroll positions stable during verification and ZIP progress updates.
- Closing or pressing Escape on the File/Folder selection popup now returns to the Standard home view instead of opening another picker.
- Maintained EN, PT-BR, and ES localization across the current interface.

### Paths and previews
- Remembered the last selected Mods folder and reuse it as the default path in future folder dialogs.
- Remembered the last successful general export destination.
- Remembered the last successful CC Links export destination separately.
- Added thumbnail fallback through The Sims 3 cache packages for resources without a usable embedded preview, including CAS and object cache selection.

### Build and workflow
- Set the current application version consistently to v3.2.0 across npm, Tauri, Cargo, and workspace lock metadata.
- Fixed the release workflow to use `veiga-s3cc-packer/` as the application project directory.
- Added frontend tests plus Rust workspace checks/tests before release builds.
- Kept the portable build matrix for Windows x64/x86/ARM64, Linux x64/x86/ARM64, macOS Intel, and macOS Apple Silicon.
- Standardized every Windows portable package to ship the executable as `Veiga's S3CC Packer.exe`.
- Added Windows-specific Tauri binary naming so release/bundled Windows builds also use `Veiga's S3CC Packer.exe`.

### Tests
- Added regression coverage for merged SkinTone extraction, ensuring the selected skin keeps its TONE + companion image resources while unrelated skin resources remain excluded.
- Added regression coverage for extracting one directly referenced Pattern from a merged package without carrying unrelated patterns.
- Added regression coverage for external thumbnail-cache lookup and cache preference.
- Added CC Links tests for export language/mode handling, valid-link counting, Compact requirements, and Missing CC Links schema generation.
- Fixed the localized Store manifest UTF-8 test fixture for accented PT-BR/ES names.

## [3.0.1] - 2026-09-25

### Fixes
- Finalized the corrected v3.0.1 application state after the local WIP snapshot.
- Aligned the application version consistently across `package.json`, the Tauri crate, and `tauri.conf.json`.

### UI
- Included the validated responsive Packer layout and related interface corrections available at the formal v3.0.1 snapshot.

## [3.0.0] - 2026-08-27

### Features
- Added `.sim` support to the S3CC Packer 3.0 development line.
- Added household matching and replacement filtering.
- Added SIMO fallback handling for saved Sims without manifests.
- Added household family-name handling for exports.

## [2.3.0] - 2026-04-18

### Historical status
- Prepared a v2.3.0 draft release and cross-platform release artifacts.
- Version marking was not fully synchronized across all version files at the beginning of this milestone.
- The GitHub release remained a draft and no `app-v2.3.0` Git tag was published.

## [2.2.0] - 2026-04-18

### Historical status
- v2.2.0 is preserved as a partial historical version marker in the repository history.
- The version was present in Tauri configuration while the other application version files were not yet synchronized.
