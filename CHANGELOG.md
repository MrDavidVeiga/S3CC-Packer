# Changelog

## [3.1.0 Beta 1] — 2026-10-27

### Interface Standard
- Library e Save Game foram ocultados da navegação da Beta 1: somente **Standard** permanece visível e acessível.
- O outer wrap dos painéis Standard recebeu bordas externas coerentes, com cantos de 8 px e recorte do conteúdo interno, conforme a geometria Fluent/WinUI 3.
- Botões indisponíveis saíram também da ordem de tabulação e da árvore de acessibilidade.

### Correções e estabilidade
- Corrigida a leitura de referências TGI textuais (KEY:TYPE:GROUP:INSTANCE e 0xTYPE-0xGROUP-0xINSTANCE) para preservar dependências de FACE/BGEO/FBLN e cadeias OBJK/VPXY/MODL/MLOD/GEOM/TXTC durante a extração de packages mesclados.
- Corrigido o agrupamento de conteúdos compartilhados por vários Sims para evitar cópias físicas desnecessárias, preservando os rótulos dos usuários e subpastas por contexto.
- Corrigida a tradução de “criador desconhecido” no relatório HTML de CC Links (recurso não exposto pela interface Beta 1).
- Reconciliados os testes Rust de dependências e organização por uso; a suíte voltou a ser obrigatória no workflow de compilação.
- Atualizados os Actions de checkout, Node.js e upload de artefatos para versões compatíveis com o runtime Node.js 24.

### Recursos da Beta 1
- Verificação e pesquisa de CC, filtros por categoria, seleção individual/coletiva, prévia, extração e exportação em .package/ZIP no modo Standard.
- Melhorias na interpretação de CASP, FACE/sliders, SkinTone/TONE, objetos, Patterns e recursos em arquivos mesclados, com nomes de recursos e Veiga Merge Manifest quando disponíveis.
- Os módulos Library, Save Game e CC Links avançado são reservados à Beta 2; não foram adicionados à Beta 1.

### Distribuição portátil — oito targets
- Windows x64, x86 e ARM64; Linux x64, x86 e ARM64; macOS Intel (x86_64) e Apple Silicon (ARM64).
- Cada artefato é específico da arquitetura, com checksum SHA-256.
- Publicação marcada como **pré-lançamento**; os builds cruzados devem ser validados em hardware real antes de serem considerados compatibilidade plenamente comprovada.

## Renumeração oficial do Packer (2026-10-22)

- Esta branch agora é **v3.1.0 | Beta 1** (versão interna `3.1.0`), mantendo integralmente as funcionalidades anteriores e distinguindo cada beta no título da janela.
- Branch ativa: `beta/v3.1.0-beta1`. Origem histórica preservada: `release/v3.2.0-beta.1`.
- O changelog abaixo foi preservado, mas seu cabeçalho de versão foi atualizado. Datas históricas indicam o estado anterior e **não** uma publicação nova em 2026-10-22.
- Metadados npm/Tauri/Rust e `Cargo.lock` atualizados; artefatos portáteis e tag de publicação manual identificam Beta 1 para evitar colisões com a outra beta.
- Esta é apenas uma renumeração e organização das betas. **Não modifica** processamento de arquivos nem integra o código da Beta 1 com o da Beta 2.
- Mapeamento completo e regras de desenvolvimento em `BETAS_ATUAIS.md`.

## WinUI 3 — padronização de geometria e controles (2026-10-22)

- Aplicada a camada compartilhada `src/winui3-strict.css` por último, seguindo a [geometria Microsoft Windows 11](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/geometry): **4 px** em controles/listas, **8 px** em overlays/dialogs, **0 px** em faces encaixadas.
- Revisadas sidebar, outer/content pane, listas, preview, botões, campos de busca, ComboBox, Theme/Idioma, menus, modais, mensagens, barra de progresso e scrollbars.
- Unificados tokens, tipografia/densidade e tratamento de estados hover/focus/pressed, mantendo as cores de cada tema, atalhos e funções de cada programa.
- Incluídos `src/winui3-strict.test.mjs`, `.github/workflows/winui3-strict-ui.yml` e `WINUI3_PARITY.md`.
- **Status:** aplicação e checagem estática; aprovação visual integral depende de inspeção em execução/Windows, DPI, acessibilidade, responsividade e testes de funções. Não representa migração para WinUI 3 nativo nem correção de bugs funcionais.


## [3.1.0 Beta 1] — historical snapshot dated 2026-10-09 (formerly 3.2.0-beta.1)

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
