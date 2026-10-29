# Veiga's S3CC Packer — Etapa 6: validação multiplataforma

**Data de abertura:** 29/10/2026
**Branch:** `beta/v3.1.0-beta2`
**Origem funcional:** commit `16a320d` (Etapa 5). As mudanças posteriores registradas neste ciclo modificam apenas workflows; o código funcional do Packer permanece igual.

## Etapa 5: pré-requisito concluído

- [x] [CI funcional dedicada](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40897729032): **success**.
- [x] Frontend e suíte Rust do workspace, cinco cenários sintéticos em disco e dois testes de integridade DBPF aprovados.
- [x] Build Windows x64 da Etapa 5 concluído.
- [ ] Teste manual de CC e saves reais ainda necessário; a etapa 5 **automatizada** não substitui essa verificação.

## Matriz da Beta 2 (8 targets)

**Execução:** [GitHub Actions #40900414735](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40900414735).
**Estado na abertura deste documento:** sete jobs em andamento/na fila; **Linux x86 reprovado na instalação de dependências**. Consultar o GitHub para os resultados mais recentes antes de considerar qualquer plataforma aprovada.

| Target | Runner | Status nesta verificação |
| --- | --- | --- |
| Windows x64 | windows-2022 | CI em andamento |
| Windows x86 | windows-2022 | CI em andamento |
| Windows ARM64 | windows-11-arm | CI em andamento |
| Linux x64 | ubuntu-22.04 | CI em andamento |
| Linux x86 | ubuntu-22.04 | **Falhou** — conflito WebKitGTK i386 |
| Linux ARM64 | ubuntu-22.04-arm | CI em andamento |
| macOS Intel | macos-15-intel | CI em andamento |
| macOS Apple Silicon | macos-15 | Na fila |

Não foi criada release, nem tag Beta 2.

## Linux x86 — diagnóstico comprovado

No [job Linux x86](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40900414735) do Ubuntu 22.04, o `apt` rejeitou `libwebkit2gtk-4.1-dev:amd64` simultaneamente a `libwebkit2gtk-4.1-dev:i386`. O log também registrou dependências `libnghttp2-dev:i386` e `libpolkit-gobject-1-dev:i386` não instaláveis nesse runner.

A verificação de Rust host x64 foi isolada do alvo i686, mas não elimina pacotes ausentes ou incompatíveis na distribuição.

### Tentativa separada com Ubuntu 24.04

- [Execução inicial #40900691724](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40900691724): falhou porque `libayatana-appindicator3-dev:i386` e `libxdo-dev:i386` não foram encontrados.
- [Nova execução #40900828406](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40900828406): removeu essas dependências ausentes da lista de instalação. **A instalação i386 do WebKitGTK no Ubuntu 24.04 passou** e o CI avançou para `cargo check --target i686-unknown-linux-gnu`. A compilação e a comprovação do binário ELF 32-bit continuam pendentes; não considerar esse target aprovado por antecipação.

Nenhum executável Linux x86 é considerado funcional sem build bem-sucedido, validação de arquitetura e teste de execução.

## Critérios de aceitação da Etapa 6

- [ ] Cada target aprovado produz um artefato de nome inequívoco, derivado do commit testado.
- [ ] Conferir SHA-256, arquitetura real do binário (PE/ELF/Mach-O) e conteúdo do artefato, não só o nome.
- [ ] Separar resultado `pass` de `fail`, `skip` e `pending`.
- [ ] Testar lançamento em cada sistema/arquitetura disponível e documentar eventuais dependências.
- [ ] Confirmar que a Beta 2 não substitui a Beta 1 publicada e que não foi criada prerelease antecipadamente.
- [ ] Resolver Linux x86 ou explicar de modo explícito que a distribuição será de sete targets, sem prometer o oitavo.

**Observação:** CI não é teste de compatibilidade com instalações reais de The Sims 3. O encerramento completo da etapa exige tanto evidência de artefatos quanto QA prático.
