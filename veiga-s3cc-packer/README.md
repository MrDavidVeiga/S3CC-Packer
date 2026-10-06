# Veiga's S3CC Packer v3.2.0

Desktop tool for identifying, verifying, extracting and exporting The Sims 3 custom content.

## Current modes

- **Standard** — analyzes supported `.sim`, `.package` and `.sims3pack` inputs against configured CC sources.
- **Library** — reads supported SavedSims/Library content and sends the selected item through the CC analysis pipeline.
- **Save Game** — reads supported save folders and can preserve usage context when exporting matched content.
- **CC Links** — matches selected CC against a personal master catalog and exports link lists in multiple formats.

## CC sources

The verifier can use Mods/Packages together with configured Downloads, DCBackup and DCCache sources. Duplicate candidates are suppressed using source priority and resource/content identity rules.

## CC Links catalogs

Supported master formats:

- CSV
- XLSX
- XLS
- XLSB
- ODS

CSV and XLSX can be edited by the Packer. XLS, XLSB and ODS remain read-only for matching. Header detection supports localized English, Portuguese and Spanish aliases, including **Creator / Converter**, and writable catalogs preserve **Type**.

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
