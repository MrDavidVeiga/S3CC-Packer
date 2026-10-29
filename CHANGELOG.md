# Changelog — Veiga's S3CC Packer

## [3.1.0 Beta 2] — Unreleased

**Development branch:** `beta/v3.1.0-beta2` · **Baseline:** official 3.1.0 Beta 1 from `main` (2026-10-29).

### Added
- No new end-user features yet. This entry will include only functionality added **after** the Beta 1 baseline.

### Improved / Fixed
- No functional changes yet. Performance, verification, interface, Library, Save Game and CC Links findings will be logged here after they are implemented and tested.

### Changed — development setup only
- Created the new Beta 2 development line from the full-featured Beta 1, with versioned window titles, branch documentation and artifact labels.
- Preserved the previous contents of `beta/v3.1.0-beta2` in `archive/v3.1.0-beta2-full-pre-rebase-20261029`.
- Kept the eight portable target definitions for manual development builds; disabled release publishing for this stage.

### Removed
- No application features or supported file formats have been removed.

### Known outstanding issues
- Linux x86 (i686) needs a valid build/CI dependency path. Beta 1 shipped seven of eight planned architectures, not a confirmed Linux x86 binary.
- Manual tests on real The Sims 3 packages, merged CC, Library files and saves are required before the Beta 2 prerelease.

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
