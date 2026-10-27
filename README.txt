What's new in v3.1.0 | Beta 1
Official development branch: `beta/v3.1.0-beta1` (promoted from the full-featured beta/v3.1.0-beta2).
Previous historical branch: `release/v3.2.0`.
Version metadata: `3.1.0`. This Beta 1 uses the complete former Beta 2 implementation; the former Standard-only Beta 1 is archived.
See `BETAS_ATUAIS.md` for the current naming and `CHANGELOG.md` for the changes and known limitations.

- Standard, Library, Save Game and CC Links are consolidated in the current application.
- Library reads supported SavedSims/Library content with thumbnails, structured Sim/Lot metadata, localized Store names, search and CC analysis.
- Save Game browsing includes search, thumbnails, world/household information and verified CC analysis with usage context.
- CC previews can fall back to The Sims 3 thumbnail cache packages when no usable embedded preview is available.
- Library Copy/ZIP exports can include the original .sim or Library .package together with the detected Packages tree.
- Verification supports content filters, file name / Instance ID / TGI search, multiple selection, Shift + click and visible-set Select All / Select None.
- Source scanning supports Mods/Packages together with configured Downloads, DCBackup and DCCache sources, including duplicate suppression.
- Merged extraction supports CASP, FACE/sliders, objects, SkinTone/TONE, custom Patterns and supported Veiga Merge Manifest metadata.
- CC Links supports localized Creator / Converter aliases, editable Type metadata, Creator ↔ Tumblr Handle suggestions, inline previews, shared-URL warnings/collabs and automatic or per-row saving.
- CC Links includes Standard and Compact export modes, Save As, export-health summaries, structured Missing CC Links reports and responsive localized HTML.
- Windows builds are configured to use Veiga's S3CC Packer.exe.
- The interface is available in English, Portuguese and Spanish.

What this tool does

S3CC Packer mode

Choose a supported Sim, Household/Lot package, Sims3Pack, or other supported input, choose the CC source locations, verify the referenced custom content, select the results you want, and export or pack those files into an output location.

The result list exposes Source information and supports filtering, search, multiple selection, Shift + click, and Select All / Select None over the currently visible filtered/search result set.

When custom content is stored inside a supported merged package, the Packer can rebuild the selected logical content instead of requiring the whole merged container. Logical names can be recovered from package resource-name metadata when available, and Veiga Merge Manifest data is used when present.

Save Game mode

Save Game mode reads a recognized save-game folder and associates discovered CC with usage contexts such as:

- Sim
- Household Objects
- Residential Lot
- Community Lot
- World
- Unresolved

Save Game analysis keeps usage context and places organized exports into usage-based output folders.

CC Links

CC Links matches selected results against a catalog and can work with master catalogs in:

- CSV
- XLSX
- XLS
- XLSB
- ODS

CSV and XLSX master catalogs can be edited and saved by the application. A backup is created before saving. XLS, XLSB, and ODS catalogs are read-only.

CC Links export formats currently supported:

- XLSX
- CSV
- Markdown
- TXT
- Tumblr text
- Mod The Sims text
- Simblr text
- Blogspot text
- HTML

HTML export uses localized labels for English, Portuguese, and Spanish.

Supported content

Current input and source handling includes:

- .sim
- .package
- .sims3pack
- recognized The Sims 3 save-game folders
- Mods/Packages sources
- Downloads Sims3Pack sources
- DCBackup
- DCCache, including supported .dbc/.ebc package containers

The exact result depends on the references present in the selected input and on the source files available for matching.

Important notes

- Keep the source files and folders used during verification available until export or ZIP creation is complete.
- Organize by Usage is a Save Game mode option.
- CSV and XLSX CC Links catalogs are writable; XLS, XLSB, and ODS remain read-only.
- A result found inside a supported merged package may be rebuilt from the resources associated with that logical item rather than copied as the entire container.
- The interface is available in English, Portuguese, and Spanish.

Cross-platform support

Validated application targets:

- Windows
- Linux
- macOS Intel
- macOS Apple Silicon

Credits and thanks

Peter Jones / S3PI
https://sourceforge.net/projects/s3pi/

Kitilith / sims3-rs
https://github.com/kitlith/sims3-rs

Find Merged CC
https://github.com/kitlith/sims3-rs/releases/tag/v0.1.1

Tashiketh / CUSTARD Sims3Pack Cleaner
https://modthesims.info/d/390235/custard-sims3pack-cleaner.html

Thanks also to Ash (cowplantcartel) for testing the tool through its development:
https://cowplantcartel.tumblr.com/

Thank you

Thank you to everyone who tests the Packer, reports problems, and helps improve support for real The Sims 3 custom-content libraries.
