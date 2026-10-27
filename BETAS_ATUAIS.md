# Veiga's S3CC Packer — Beta 1 oficial (implementação completa)

**Atualizado em 27 de outubro de 2026.**

## Decisão de versionamento

A antiga **v3.1.0 Beta 2** torna-se a **v3.1.0 Beta 1 oficial** por reunir o conjunto completo de recursos. A implementação Standard-only que anteriormente tinha o nome Beta 1 fica arquivada como histórico e não deve ser usada para a distribuição atual.

| Referência | Situação |
| --- | --- |
| `beta/v3.1.0-beta1` | Beta 1 oficial, baseada na implementação completa da antiga Beta 2 |
| `beta/v3.1.0-beta2` | Cópia histórica intacta da implementação completa, antes da promoção |
| `archive/v3.1.0-beta1-standard-20261027` | Cópia histórica da antiga Beta 1 Standard |
| `release/v3.2.0` | Histórico de origem da implementação completa |
| `release/v3.2.0-beta.1` | Histórico da implementação Standard |

## Recursos incluídos na Beta 1 oficial

- **Standard:** verificação, filtros, busca, seleção, previews, extração/ZIP e leitura de CASP, FACE, objetos, SkinTone/TONE, Patterns e packages mesclados.
- **Library:** Sims, famílias, lotes, miniaturas, metadados e análise de CC.
- **Save Game:** leitura de saves, Sims e lotes, fontes de CC e identificação de recursos utilizados.
- **CC Links:** associação de catálogos, formatos de exportação Standard/Compact e relatórios de links faltantes.
- Interface Fluent/WinUI 3 adaptada ao Tauri/WebView; não é uma aplicação WinUI nativa.

**Library e Save Game devem permanecer visíveis**, ao contrário da antiga Beta 1 Standard. Não importar o gate `RELEASE_FEATURES` da implementação Standard arquivada.

## Build e publicação

- Versão interna: `3.1.0`. Nome da janela: `Veiga's S3CC Packer v3.1.0 | Beta 1`.
- Tag pretendida: `app-v3.1.0-beta1`; não reutilizar a tag anterior Beta 2.
- O workflow portátil mantém oito targets: Windows x64/x86/ARM64; Linux x64/x86/ARM64; macOS Intel/Apple Silicon.
- **Não publicar automaticamente por renomeação.** Exigir CI completa, artefatos gerados e checagem de integridade. O target Linux x86 falhou na matriz da antiga Beta 1 Standard e ainda precisa de validação própria nesta implementação.
- Os binários de ambas as versões compartilham o identificador do aplicativo: instalações lado a lado podem substituir uma à outra.
- A inspeção visual real no Windows e os testes com packages/saves reais são pendências de QA antes de declarar a versão completamente validada.

## Continuidade

A implementação completa é a linha principal da **Beta 1 oficial**. Futuras Betas devem ser numeradas a partir dela, preservando os branches históricos e rastreando as diferenças de recursos e correções no `CHANGELOG.md`.
