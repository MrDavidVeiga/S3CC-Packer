# Changelog — Veiga's S3CC Packer

## [3.1.1] — Maintenance release V3.1.1 (2026-12-14)

### Summary — changes since V3.1.0

A UI-consistency pass that aligns the Packer with the Splitter and the Manager, plus a system-theme fix.

### Fixed

- **System theme no longer forces black button text.** The accent foreground was derived from the Windows accent colour's luminance, which turned button text black when that accent was pale. Button foreground now always follows the shared Fluent tokens (white on dark), matching the Splitter and the Manager.

### Changed

- **Version label moved above the social divider** in the footer, and **removed from the title bar** — the title bar shows the app name only; the version stays in the OS window/taskbar title.
- Disabled buttons are shown in grey.
- Focus indication unified to a single Fluent outline, replacing the previous double box-shadow ring.
- "Recursos" box: body text at 14px and an 8px corner radius (WinUI).

### Interface parity

- Selected-row fill, row inset, and focus/disabled/hover states aligned with the Splitter.
- **Standard geometry** aligned with the Manager/Splitter: header height, dropdown position, search field (magnifier and placeholder) and general spacing.
- **Standard list chrome:** same filter, header, checkbox column and header "select visible" control as the Manager and Splitter.
- Pill-style scrollbar; progress popup with a counter and a Cancel button that actually stops the backend work (verify/export/zip) and removes any partial zip, with no error dialog on a user cancel.
- Category is derived only from the CASP ClothingType (s3pi BodyTypes), never from the file name: hair/makeup/clothing with "eye" in the title no longer land in Eyes, and previously unmapped types (Scalp, Face, Shoes, FirstAccessory, EyeColor, pet parts/coats/accessories) classify correctly. Export folders follow the same corrected mapping.
- Caption (window) buttons locked to the shared standard.
- Preview sidebar no longer repeats the **Instance** line — the TGI already contains it.

## [3.1.0] — Final release V3.1.0 (2026-12-07)

### Summary — changes since the public V3.0.1

Compared with the previous public release (V3.0.1, which only fixed a verification failure when the game installation was not detected), V3.1.0 adds:

- **Smarter skin handling** (ported from S3CC Splitter V2.0.0): tones with the same title plus a suffix are grouped as one skin ("GLAM SKIN_Alien" joins "GLAM SKIN"); a tone brings the textures it references even without names; tones are flagged as EA default vs. likely non-default, and EA skin texture slots are labeled by age.
- **Game-folder detection that understands localized names** (Os Sims 3, Los Sims 3, Les Sims 3, Die Sims 3…) and OneDrive-redirected Documents, instead of requiring a folder literally named "The Sims 3".
- **A hardened, faster package engine** (synced from the Splitter): malformed/truncated packages no longer crash the app, thumbnail caches are memory-mapped, and Verify/Export are multi-threaded with O(1) lookups.
- **An interface standardized with the Splitter** (Language/Theme controls, icons, selection buttons, input button and hint, theme circles, tooltip behavior).
- **Smaller, cleaner builds** (LTO, a 2.8 KB icon-font subset, ~580 lines of dead code and unused dependencies removed).
- **All eight platform targets**, including Linux x86, which the 27/10 prerelease could not build.

The sections below detail each area.

### Added — skin detection synced with Veiga's S3CC Splitter V2.0.0
- Skin tones with the same title plus a suffix are grouped as one skin: "GLAM SKIN_Alien" now joins "GLAM SKIN" instead of showing as a separate skin, as long as they share a texture.
- A skin tone now brings the DDS/PNG textures it references in its own data, so its textures stay with it even when the package has no names (no _KEY).
- Skin tones are classified as EA default replacements or likely non-default using the known EA tone IDs, and EA skin texture slots (including the toddler body normal map) are labeled by age (adulto/infantil).

### Fixed
- Library and Save Game detection no longer assume the game-data folder is literally named `The Sims 3`. Discover existing directories below `Documents/Electronic Arts` and redirected OneDrive Documents using actual The Sims 3 folder structure.
- Supports names such as `Os Sims 3`, `Los Sims 3`, `Les Sims 3`, `Die Sims 3`, `De Sims 3` and other localized names with recognizable TS3-specific `SavedSims`, `Library`, `DCCache` or `.sims3` save directories.
- Selected game folder, Mods/Packages, SavedSims and Save Game paths continue to resolve to the same profile. Other games (including The Sims 2 and 4) must not be mistaken for a TS3 profile.
- Manual folder selection instructions updated in English, Portuguese and Spanish. Includes five filesystem regression tests for localized roots, OneDrive, unknown-language folder names and false-positive avoidance.

### Fixed — package engine synced with Veiga's S3CC Splitter V2.0.0
- **NMAP parsing:** no longer uses `Vec::set_len` on uninitialized `String` values. A malformed or very large NMAP could corrupt the heap and crash the app before the package was shown; entries are now read one at a time and the count is capped by the bytes available (port of Splitter `fedaa17`).
- **DBPF reading (`sims3-core`):** truncated headers, index ranges outside the file, inconsistent index sizes and resources pointing past the end of the file now return an error instead of panicking. Adds O(1) lookups by TGI, Instance and Type (`entry_index`, `entries_for_instance`, `entries_for_type`) (port of Splitter `d93521f`).
- **DBPF writing/validation (`sims3-pack`):** overflow-safe index-length check and validation that every resource range lies inside the file before reading/copying data (port of Splitter `fe1db7c`).
- **Thumbnail cache preview:** `CASThumbnails`/`ObjectThumbnails`/`DownloadsThumbnails.package` are memory-mapped instead of copied whole into RAM (they can reach several GB), and a failure while reading them falls back to "no preview" instead of aborting the task (port from Splitter).
- **Dependency scan speed (Verify/Export):** TGI lookups use the new O(1) index, and the instance scan inside OBJD/MODL/MLOD/TXTC/XML payloads is now proportional to the payload size instead of payload × number of resources.
- **32-bit builds:** opening a package too large to map now explains that the x64 build is needed.
- Public API only grows; no Packer call site needed changes. Includes the Splitter's unit tests for these cases.

### Changed — interface standardized with Veiga's S3CC Splitter V2.0.0
- **Language and Theme controls:** text, sizes, EN/PT/ES trigger (76 px, 8 px gap to the arrow), language list (selected code hidden, 12 px options) and Theme flyout now match the Splitter exactly — new `src/splitter-parity.css`, copied from the Splitter's `manager-layout-parity.css`. The "Language:" label uses the secondary text color and the selected theme is marked by the check only, as in the Splitter.
- **Theme circles:** each sample shows the theme accent and its real surface (diagonal split), same as the Splitter; Mean Girls is "Meninas Malvadas" (PT) / "Chicas Malas" (ES).
- **Action icons:** Copy CCs, Pack CCs and Clear List use the Splitter's stroke SVG icons; CC Links gets a link icon in the same style (replaces the PNG masks).
- **Selection buttons:** "Select All / Select None", "Selecionar Tudo / Selecionar Nenhum", "Seleccionar Todo / Deseleccionar Todo".
- **Standard input:** button is now "Abrir arquivo ou pasta" / "Open file or folder" / "Abrir archivo o carpeta" (fits on one line) and the hint below it uses the Splitter layout: "Selecione ou arraste aqui" plus a short format line `.sim • .package • .sims3pack • .sims3`.
- **Tooltips:** a click now closes the tooltip and an open flyout is never covered by its button's tooltip (it used to hide the first language option).

### Performance
- **Verify CCs reads only what it needs:** packages from Mods, Downloads, DCBackup and DCCache are memory-mapped instead of being copied whole into RAM, parsed once instead of twice, and scanned on all CPU cores (results are merged in the original order, so the list is identical). Large Mods folders and DCCache files no longer have to be read completely from disk.
- **Smaller executables:** release builds use link-time optimization, one codegen unit and stripped symbols.
- **Smaller icon font:** the whole Font Awesome package was bundled for six glyphs. `src/ui/icons.css` now uses "S3CC UI Icons", a 2.8 KB subset of the same Font Awesome Free 6.7.2 fonts (identical outlines and metrics — icons render pixel-for-pixel as before), shared with the Splitter. Disabled filter/language options use the Splitter's 0.55 opacity.
- **Cleanup:** removed about 580 lines of code inherited from the Splitter that no screen used (`export_selected_resources`, `zip_selected_resources`, `get_resource_preview`, `scan_package_resources` and helpers) and the unused `sha2`, `generic-array` and `thiserror` dependencies of the package crates.

**Distribution note:** V3.1.0 drops the temporary development label from the window title, versions, artifact names (`Veigas_S3CC_Packer_V3.1.0_<platform>`) and release tag (`app-v3.1.0`). The executables of the 27/10/2026 prerelease are unchanged until the V3.1.0 release is published.

---

## [3.1.0 prerelease] — 2026-10-27

**Prerelease:** [27/10/2026 prerelease](https://github.com/MrDavidVeiga/S3CC-Packer/releases/tag/app-v3.1.0-beta1) · **Source:** `main`

### Comparison baseline

This entry lists **differences only**, using the previous full-featured `release/v3.2.0` and `release/v3.3.0`–`release/v3.7.0` branches as the primary baseline. The archived Standard-only edition is a **separate comparison**, not the source of claims about new functionality in the full-featured branch.

### Added — compared with the previous full-featured branches

- An official, versioned **3.1.0 prerelease** built from `main`.
- Release-specific CI verification for version consistency, Windows x64 build/tests, and portable artifact publishing, including **SHA-256 checksums** and explicit checks for the seven architectures included in this release.
- Dedicated version identity tests and version/release documentation.

**No new application features were introduced relative to the earlier full-featured 3.2.0–3.7.0 code.** In particular, Standard, Library, Save Game, CC Links, merged-CC extraction and the Fluent/WinUI 3 interface were already present in that implementation.

### Changed / improved — release and distribution

- Promoted the previous **full-featured** implementation to the **official 3.1.0 prerelease**. Synchronized the application/window title, npm/Rust/Tauri release metadata, branch convention, artifact names and prerelease tag, without changing the application's existing full-featured behavior.
- Made the complete implementation the source of `main`, keeping the old branches available as historical references.
- Published **seven verified CI build artifacts**: Windows x64, x86 and ARM64; Linux x64 and ARM64; macOS Intel and Apple Silicon. Each downloadable ZIP is covered by `SHA256SUMS.txt`.
- Kept the release marked as a **prerelease** rather than presenting automated compilation as proof of complete manual compatibility.

### Removed / deprecated

- **Retired the Standard-only edition as the current distribution**, preserving its source in `archive/v3.1.0-beta1-standard-20261027`. Its Standard-only navigation restriction is not part of this full-featured release.
- **No end-user modules or processing features were removed** relative to the prior full-featured 3.2.0–3.7.0 branches.
- **Linux x86 (i686) is not shipped:** the planned eighth target failed because the required 32-bit Linux GUI dependencies could not be provided in the CI environment. This is a missing build, **not** a claim that Linux x86 support was successfully tested or deliberately removed from the source.

### What becomes available compared with the archived Standard-only edition

- **Library**, **Save Game** and the complete **CC Links** workflows are available alongside Standard.
- The complete branch's Library/Save Game analysis, catalog/export tooling and Fluent/WinUI 3 shell replace the Standard-only edition's limited interface.

These capabilities **are inherited from the former full-featured 3.2.0–3.7.0 implementation**; they are **not new features created for this release**.

### Validation note

CI checks and published checksums confirm the automated build and artifact checks described above. Manual testing on each OS, with real The Sims 3 packages, merged CC and save files, is still recommended.

---

**Historical sources:** [v3.2.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.2.0) · [v3.3.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.3.0) · [v3.4.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.4.0) · [v3.5.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.5.0) · [v3.6.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.6.0) · [v3.7.0](https://github.com/MrDavidVeiga/S3CC-Packer/tree/release/v3.7.0) · [archived Standard-only edition](https://github.com/MrDavidVeiga/S3CC-Packer/tree/archive/v3.1.0-beta1-standard-20261027)
