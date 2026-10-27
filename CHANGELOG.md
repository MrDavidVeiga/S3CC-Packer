# Changelog

## [3.1.0 Beta 1] — promoção oficial da implementação completa (2026-10-27)

- A antiga **3.1.0 Beta 2** passou a ser a **Beta 1 oficial**, porque inclui o Standard completo, Library, Save Game e CC Links. Nenhum módulo da implementação completa foi removido.
- A antiga Beta 1 Standard foi preservada em `archive/v3.1.0-beta1-standard-20261027`; a antiga Beta 2 permanece em `beta/v3.1.0-beta2` como origem intacta.
- Renomeados os títulos do aplicativo, metadados de lançamento, notas e artefatos portáteis de `Beta2` para `Beta1`, mantendo a versão interna `3.1.0`.
- A distribuição portátil continua abrangendo oito targets (Windows x64/x86/ARM64; Linux x64/x86/ARM64; macOS Intel/ARM64). Publicação depende de CI e QA; **não houve release publicada durante esta promoção**.
- Preservadas as correções e recursos da linha completa, incluindo leitura de dependências, organização por uso, localização, previews, manifestos e exportações. A política de branches foi atualizada em `BETAS_ATUAIS.md`.

## Histórico da numeração anterior (2026-10-22; substituído em 2026-10-27)

- Esta branch agora é **v3.1.0 | Beta 2** (versão interna `3.1.0`), mantendo integralmente as funcionalidades anteriores e distinguindo cada beta no título da janela.
- Branch ativa: `beta/v3.1.0-beta2`. Origem histórica preservada: `release/v3.2.0`.
- O changelog abaixo foi preservado, mas seu cabeçalho de versão foi atualizado. Datas históricas indicam o estado anterior e **não** uma publicação nova em 2026-10-22.
- Metadados npm/Tauri/Rust e `Cargo.lock` atualizados; artefatos portáteis e tag de publicação manual identificam Beta 2 para evitar colisões com a outra beta.
- Esta é apenas uma renumeração e organização das betas. **Não modifica** processamento de arquivos nem integra o código da Beta 1 com o da Beta 2.
- Mapeamento completo e regras de desenvolvimento em `BETAS_ATUAIS.md`.

## WinUI 3 — padronização de geometria e controles (2026-10-22)

- Aplicada a camada compartilhada `src/winui3-strict.css` por último, seguindo a [geometria Microsoft Windows 11](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/geometry): **4 px** em controles/listas, **8 px** em overlays/dialogs, **0 px** em faces encaixadas.
- Revisadas sidebar, outer/content pane, listas, preview, botões, campos de busca, ComboBox, Theme/Idioma, menus, modais, mensagens, barra de progresso e scrollbars.
- Unificados tokens, tipografia/densidade e tratamento de estados hover/focus/pressed, mantendo as cores de cada tema, atalhos e funções de cada programa.
- Incluídos `src/winui3-strict.test.mjs`, `.github/workflows/winui3-strict-ui.yml` e `WINUI3_PARITY.md`.
- **Status:** aplicação e checagem estática; aprovação visual integral depende de inspeção em execução/Windows, DPI, acessibilidade, responsividade e testes de funções. Não representa migração para WinUI 3 nativo nem correção de bugs funcionais.


## Histórico da implementação completa — anteriormente 3.1.0 Beta 2 (v3.2.0)

### Features
- Consolidated Standard, Library, Save Game, and CC Links into the current v3.1.0 Beta 1 official application line.
- Added Library browsing for Sim, Household, Household + Lot, and Lot content with thumbnails, readable metadata, search, and CC analysis.
- Added Save Game browsing with search, thumbnails, world/household metadata, and CC analysis using the same verified-results interface as Standard.
- Added automatic CC source handling for supported Mods, Downloads, DCBackup, and DCCache content.
- Added CC Links catalog matching with writable CSV/XLSX catalogs and read-only XLS/XLSB/ODS matching support.
- Added Standard and Compact CC Links export modes with Save As, multiple output formats, export-health summary, and structured Missing CC Links reports.

### Library and previews
- Restored structured LDES parsing for lot names, dimensions, type, and subtype.
- Restored SIME-based Saved Sim names, Unicode-safe Library names, and localized Store package names from manifests according to the interface language.
- Added thumbnail fallback through The Sims 3 thumbnail cache packages when a package has no usable embedded preview.
- Added Library source-file inclusion in Copy and ZIP exports so the original .sim or Library .package can accompany the detected Packages tree.
- Added clickable Library preview behavior for revealing the selected source file.
- Kept Library and Save Game scroll positions stable during verification, preview loading, and ZIP progress.

### Core extraction
- Synchronized merged-package SkinTone/TONE dependency discovery with the S3CC Splitter.
- Preserved and normalized technical _KEY resource-family names used to rebuild logical content from merged packages.
- Added Merge Manifest anchor fallback for supported modern Splitter merges.
- Added PTRN/Pattern to automatic logical CC matching and isolated merged extraction.
- Kept CASP, FACE/sliders, OBJD objects, and VPXY/MODL/MLOD/GEOM/TXTC dependency chains covered by explicit regression tests.

### CC Links
- Added localized Creator / Converter header aliases in English, Portuguese, and Spanish.
- Preserved editable Type metadata in writable catalogs.
- Added Creator ↔ Tumblr Handle suggestions from the master catalog.
- Added inline CC preview during identification.
- Added warnings when the same URL is associated with different creators, with an explicit collaboration exception.
- Added optional autosave plus per-row manual saving while retaining the full Save Changes action.
- Standard exports include confirmed rows with valid links; unresolved, possible, missing, or invalid links are written to Missing CC Links reports.
- Compact exports additionally require Type and deduplicate Type + URL.
- Added a responsive multilingual HTML export using the Packer palette, without CC thumbnails or site/favicons.

### UI and usability
- Kept the provisional text title “Veiga's S3CC Packer” in the sidebar; no sidebar-logo replacement is included in this state.
- Closing or pressing Escape on the File/Folder selection prompt returns to Standard instead of opening another picker.
- Remembered the last selected Mods folder, general export folder, and CC Links export folder.
- Reused the Standard verified-results interface in a modal for Library and Save Game analysis.
- Kept EN, PT-BR, and ES localization across the current interface.

### Windows packaging
- Added Windows-specific Tauri binary naming so Windows builds use `Veiga's S3CC Packer.exe`.

### Tests
- Added regression coverage for merged SkinTone extraction and companion resources.
- Added regression coverage for isolated merged Pattern extraction.
- Added regression coverage for CASP, FACE/BGEO/FBLN, and OBJD/OBJK/VPXY/MODL/MLOD/GEOM/TXTC dependency closures.
- Added regression coverage for external thumbnail-cache lookup and cache preference.
- Added CC Links tests for localized Creator / Converter headers, Type persistence, Standard/Compact behavior, shared URLs by creator, and export summaries.
- Added Library parsing tests for structured LDES/SIME/save metadata and localized Store manifest names.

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
