# Changelog

## WinUI 3 — padronização de geometria e controles (2026-10-22)

- Aplicada a camada compartilhada `src/winui3-strict.css` por último, seguindo a [geometria Microsoft Windows 11](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/geometry): **4 px** em controles/listas, **8 px** em overlays/dialogs, **0 px** em faces encaixadas.
- Revisadas sidebar, outer/content pane, listas, preview, botões, campos de busca, ComboBox, Theme/Idioma, menus, modais, mensagens, barra de progresso e scrollbars.
- Unificados tokens, tipografia/densidade e tratamento de estados hover/focus/pressed, mantendo as cores de cada tema, atalhos e funções de cada programa.
- Incluídos `src/winui3-strict.test.mjs`, `.github/workflows/winui3-strict-ui.yml` e `WINUI3_PARITY.md`.
- **Status:** aplicação e checagem estática; aprovação visual integral depende de inspeção em execução/Windows, DPI, acessibilidade, responsividade e testes de funções. Não representa migração para WinUI 3 nativo nem correção de bugs funcionais.


## [3.2.0-beta.1] - 2026-10-09

### Standard
- Refined the core Standard verification and export workflow.
- Improved filtering, search, selection and supported merged-package handling.
- Improved logical extraction for CASP, FACE/sliders, objects, SkinTone/TONE and custom Patterns.
- Added supported resource-name and Veiga Merge Manifest fallbacks.
- Improved preview fallback and progress stability.
- Preserved the provisional text title; the unfinished sidebar logo is not included.
- Windows builds use `Veiga's S3CC Packer.exe`.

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
