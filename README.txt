Veiga's S3CC Packer V3.1.0

Desktop tool for identifying, verifying, extracting and exporting The Sims 3 custom content.

Detailed change history, known issues and contributor credits: see CHANGELOG.md in this branch.

What's included in V3.1.0

- Standard, Library, Save Game and CC Links modes are available in the same application.
- Results can be filtered and searched by file name, Instance ID or TGI, with multiple selection, Shift + click, and Select All / Select None limited to the visible result set.
- Preview, themed dialogs, and the responsive EN/PT/ES interface are integrated into the current workflow.
- Verification can use Mods/Packages together with configured Downloads, DCBackup and DCCache sources.
- Duplicate candidates are suppressed using source priority and resource/content identity rules, so the same custom content is not listed or copied more than once.
- Supported merged-package reconstruction includes CASP, FACE/sliders, objects, SkinTone/TONE, custom Patterns and supported Veiga Merge Manifest/resource-name metadata.
- Library exports can include the selected source .sim or Library .package together with the detected Packages tree.
- The portable build workflow covers Windows x64, Windows x86, Windows ARM64, Linux x64, Linux x86, Linux ARM64, macOS Intel, and macOS Apple Silicon.

Additional capabilities included in V3.1.0

Skin detection

- Skin detection was brought over from Veiga's S3CC Splitter V2.0.0.
- Tones whose title is another tone's title plus a suffix, such as "GLAM SKIN_Alien" beside "GLAM SKIN", are grouped as a single skin when they share textures.
- Each skintone brings the DDS/PNG textures referenced in its own data, so textures stay with the skin even without names (no _KEY).
- Skintones are classified as Default Replacement or likely Non-default based on known EA tone IDs, and EA skin texture slots are labeled by age (adult/toddler), including the toddler body normal map.

External thumbnail-cache fallback

- If detected custom content has no usable embedded preview, Packer can check The Sims 3 thumbnail cache packages.
- It checks CASThumbnails.package, ObjectThumbnails.package, and DownloadsThumbnails.package.
- A preview embedded in the source package takes priority. If no matching cache entry exists, the preview can remain unavailable.

What this tool does

Standard mode

Choose a supported Sim, Household/Lot package, Sims3Pack, or other supported input, choose the CC source locations, verify the referenced custom content, select the results you want, and export or pack those files into an output location.

The result list exposes Source information and supports filtering, search, multiple selection, Shift + click, and Select All / Select None over the currently visible filtered/search result set.

When custom content is stored inside a supported merged package, the Packer can rebuild the selected logical content instead of requiring the whole merged container. Logical names can be recovered from package resource-name metadata when available, and Veiga Merge Manifest data is used when present.

Library mode

Library browses SavedSims/Library content with thumbnails, structured metadata, localized Store names, search and CC analysis.

Library Copy/ZIP exports can include the original .sim or Library .package together with the detected Packages tree.

Save Game mode

Save Game mode browses supported saves with thumbnails and search, then analyzes CC while preserving usage context.

Discovered CC can be associated with usage contexts such as:

- Sim
- Household Objects
- Residential Lot
- Community Lot
- World
- Unresolved

Save Game analysis keeps usage context and places organized exports into usage-based output folders.

CC Links mode

CC Links matches selected CC against a personal master catalog and exports link lists in Standard or Compact mode.

Supported master formats:

- CSV
- XLSX
- XLS
- XLSB
- ODS

CSV and XLSX can be edited by the Packer. XLS, XLSB and ODS remain read-only for matching. Header detection supports localized English, Portuguese and Spanish aliases, including Creator / Converter, and writable catalogs preserve Type.

CC Links also supports Creator / Tumblr Handle suggestions, inline previews, shared-URL/collaboration handling, autosave or per-row saving, Standard/Compact exports, structured Missing CC Links reports and responsive localized HTML.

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
- The Packer interface is available in English, Portuguese, and Spanish.

Cross-platform support

Validated application targets:

- Windows x64
- Windows x86
- Windows ARM64
- Linux x64
- Linux x86
- Linux ARM64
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
