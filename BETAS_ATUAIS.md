# Veiga's S3CC Packer — desenvolvimento da v3.1.0 Beta 2

**Atualizado em 29 de outubro de 2026.**

## Organização oficial

| Referência | Situação |
| --- | --- |
| `main` | Beta 1 oficial publicada (base de origem da Beta 2) |
| `beta/v3.1.0-beta1` | Branch preservada da Beta 1 oficial |
| `beta/v3.1.0-beta2` | Nova versão em desenvolvimento, iniciada a partir de `main` |
| `archive/v3.1.0-beta2-full-pre-rebase-20261029` | Histórico intacto da antiga branch Beta 2, anterior à renumeração |
| `archive/v3.1.0-beta1-standard-20261027` | Histórico da antiga Beta 1 somente Standard |
| `app-v3.1.0-beta1` | Prerelease oficial publicada; não alterar nem sobrescrever |

A implementação completa que era chamada Beta 2 foi promovida à Beta 1 oficial em 27/10/2026. A nova Beta 2 começa **da Beta 1 completa no `main`**, não da antiga branch Beta 2 arquivada.

## Escopo da Beta 2

A Beta 2 conserva os quatro módulos **Standard, Library, Save Game e CC Links**, com a mesma interface Fluent/WinUI 3 adaptada ao Tauri/WebView. Nenhum desses módulos será ocultado, removido ou marcado como novidade apenas pela renumeração.

A etapa 1 inclui somente preparação de branch, identificação, documentação, testes e workflows. **Ainda não há correções funcionais nem novos recursos aprovados para a Beta 2.** Eles serão definidos após a auditoria da etapa 2.

## Versão, builds e segurança

- Versão interna npm/Rust/Tauri: `3.1.0`.
- Identificação visual: `Veiga's S3CC Packer v3.1.0 | Beta 2`.
- Identificadores futuros de artefatos: `S3CC-Packer-v3.1.0-Beta2-...`.
- Tag de release **reservada, ainda não criada:** `app-v3.1.0-beta2`.
- A matriz de **oito targets** é mantida como workflow manual de desenvolvimento, sem etapa de publicação automática.
- O workflow Tauri de publicação é mantido **desativado** na branch Beta 2 até aprovação final na etapa 7.
- O workflow antigo de release da Beta 1 permanece histórico e está condicionado a um SHA específico de `main`; não faz parte da publicação Beta 2.
- Linux x86 (i686) não possui build validado na Beta 1 devido a dependências do runner e deve ser tratado como pendência, nunca como suportado por pressuposição.

## Fluxo de trabalho

1. Preparar a nova Beta 2 (esta etapa).
2. Auditar Standard, Library, Save Game, CC Links e formatos suportados.
3. Corrigir bugs e otimizar desempenho com medições antes/depois.
4. Revisar interface, acessibilidade e comportamento Windows.
5. Executar regressões Rust/JS e testes com conteúdo real.
6. Validar os artefatos multiplataforma.
7. Documentar somente alterações efetivas, integrar em `main` e publicar a Beta 2 como prerelease.

Nenhuma publicação ou merge para `main` é autorizada pela simples preparação da branch.
