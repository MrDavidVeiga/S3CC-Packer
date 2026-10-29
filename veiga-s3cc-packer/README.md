# Veiga's S3CC Packer v3.1.0 | Beta 2 (development)

Desktop tool for identifying, verifying, extracting and exporting The Sims 3 custom content.

## Current modes

- **Standard** — analyzes supported `.sim`, `.package` and `.sims3pack` inputs against configured CC sources.
- **Library** — browses SavedSims/Library content with thumbnails, structured metadata, localized Store names, search and CC analysis.
- **Save Game** — browses supported saves with thumbnails and search, then analyzes CC while preserving usage context.
- **CC Links** — matches selected CC against a personal master catalog and exports link lists in Standard or Compact mode.

## Verification and extraction

The verifier can use Mods/Packages together with configured Downloads, DCBackup and DCCache sources. Duplicate candidates are suppressed using source priority and resource/content identity rules.

Supported merged-package reconstruction includes CASP, FACE/sliders, objects, SkinTone/TONE, custom Patterns and supported Veiga Merge Manifest/resource-name metadata. Preview loading can fall back to The Sims 3 thumbnail cache packages when a usable embedded preview is unavailable.

Library exports can include the selected source `.sim` or Library `.package` together with the detected Packages tree.

## CC Links catalogs

Supported master formats:

- CSV
- XLSX
- XLS
- XLSB
- ODS

CSV and XLSX can be edited by the Packer. XLS, XLSB and ODS remain read-only for matching. Header detection supports localized English, Portuguese and Spanish aliases, including **Creator / Converter**, and writable catalogs preserve **Type**.

CC Links also supports Creator ↔ Tumblr Handle suggestions, inline previews, shared-URL/collaboration handling, autosave or per-row saving, Standard/Compact exports, structured Missing CC Links reports and responsive localized HTML.

## Windows executable

Windows packaging uses:

`Veiga's S3CC Packer.exe`

## Development

From `veiga-s3cc-packer`:

```bash
npm install
npm test
npm run build
npm run tauri dev
```

Rust tests are run from the repository root with:

```bash
cargo test -p veiga-s3cc-packer
```
