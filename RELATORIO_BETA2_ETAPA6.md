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


## Atualização — matriz isolada 7 + 1 (29/10/2026)

Para impedir que a falha de instalação multiarch do WebKitGTK reprove simultaneamente a distribuição das outras plataformas, a Beta 2 agora utiliza **dois workflows complementares**:

- [Matriz de sete targets — #40901887521](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40901887521): Windows x64/x86/ARM64, Linux x64/ARM64 e macOS Intel/Apple Silicon. Cada artefato inclui identificador do commit e SHA-256 gerado após a compilação.
- [Linux i686 nativo em Debian Bookworm — #40902058988](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40902058988): compila dentro de um userspace i386, exige existência física de um **ELF 32-bit Intel 80386**, e só então permite upload do binário e hash.
- [CI de identidade/frontend após a divisão — #40901887947](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40901887947): **success**. Corrigido o teste que esperava oito targets dentro de um único arquivo para exigir sete + um.
- [Tentativa Linux i686 em Ubuntu 24.04 — #40900828406](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40900828406): via cross-compilation, útil como diagnóstico independente; seu resultado só conta quando houver binário ELF32 comprovado.

O primeiro teste em Debian instalou satisfatoriamente as bibliotecas de 32 bits, mas foi interrompido por uma checagem indevida de `pkg-config xdo` (a dependência é validada por arquivos reais de desenvolvimento). Também foram corrigidos os testes de identidade que falharam na primeira reorganização (`7 !== 8`). As execuções acima substituem essas tentativas; conferir conclusões individualmente no GitHub.

**Critério:** não declarar oito targets aprovados, não mover a Beta 2 para `main` e não criar tag/release enquanto qualquer plataforma estiver reprovada, pendente ou sem artefato verificável. A compilação e seus checksums não equivalem a teste funcional manual em hardware real.


## Linux x86 — ELF32 comprovado

**Primeiro resultado positivo:** [GitHub Actions #40900828406](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40900828406) — `success`.

- O build Ubuntu 24.04 instalou WebKitGTK i386, compilou o workspace para `i686-unknown-linux-gnu`, gerou o binário Tauri e aprovou a verificação `file ... ELF 32-bit ... Intel 80386`.
- Artefato real `S3CC-Packer-v3.1.0-Beta2-S3CC-Packer-Linux-x86`, ID `12910415543` (10,15 MB compactado).
- SHA-256 do executável: `9f73315e24a8ec792b545fa2d283675d4c7e46d0fb703b3a69fd9d4773183dad`.
- Confirmação independente do artefato: cabeçalho `ELFCLASS32`, `e_machine=3 (Intel 80386)`, SHA-256 correspondente ao arquivo da CI.
- O workflow independente do Linux x86 foi restaurado à **implementação Ubuntu 24.04 já comprovada**, com a suíte de frontend da Beta 2 e melhorias no ZIP de distribuição. [Nova execução](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40902542706); a execução independente mais recente concluiu com `success` e seu artefato foi auditado com sucesso (detalhes abaixo).
- A tentativa Debian i386 ajudou a verificar a disponibilidade das dependências, mas **não produziu binário aprovado**; não usá-la como evidência de suporte.

**Atenção:** sucesso de compilação/ELF32 não comprova instalação e operação no hardware do usuário. A matriz dos outros sete destinos continua com validações próprias. Não lançar Beta 2 antes de aprovar o conjunto e executar QA manual.

## Fechamento da matriz de compilação e auditoria binária — 29/10/2026

**Resultado da CI: 8 de 8 jobs `success`, cada um com artefato ZIP disponível.**

- [Matriz principal, 7 targets — run #40901887521](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40901887521): concluída com `success`, commit `908052e67c602ffe61f93468c4d83f9d9474a057`.
- [Linux i686 independente — run #40902542706](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40902542706): concluído com `success`, commit `ed75f27d12c4889f52a7e0da208b0bc9101972a7`.
- A comparação desses commits mostra mudanças somente em `.github/workflows/packer-beta2-linux-i686-ci.yml` e neste relatório; não houve diferença de código funcional do Packer entre os commits dos dois conjuntos de builds.
- Os oito ZIPs foram obtidos pelo GitHub Actions e inspecionados independentemente: 3 entradas em cada ZIP (binário, `SHA256SUMS.txt` e `BUILD_INFO.txt`), verificação CRC de todas as entradas, nenhum caminho perigoso, SHA-256 recalculado sobre o executável, nome do arquivo consistente com o manifesto, commit declarado consistente com o run, cabeçalho/identificador de arquitetura PE, ELF ou Mach-O em conformidade com o target anunciado. **8/8 passaram essas verificações.**
- Os valores abaixo são os SHA-256 **dos executáveis dentro de cada ZIP** (não dos ZIPs em si).

| Target | ID do artefato | Arquitetura efetiva | Commit CI | SHA-256 do executável | Auditoria |
| --- | ---: | --- | --- | --- | --- |
| Windows x64 | 12910696486 | PE x64 | `908052e67c60` | `ab64d014bdc4b7d2f88e2cab17e0ad1262cb3362a9519254b52646006415170d` | PASS |
| Windows x86 | 12910008796 | PE i386 | `908052e67c60` | `7e3cfb75dbc025d6128ac82ca31397cb26d3bb1c86c0bfcf9794517e562535fb` | PASS |
| Windows ARM64 | 12911125223 | PE ARM64 | `908052e67c60` | `205e668f7f4d20aec5c2ed82eec22c4fe986312132ac3273d5c5bb0d15e4ac8b` | PASS |
| Linux x64 | 12911095357 | ELF64 x86-64 | `908052e67c60` | `a0cb7369848809c98808ad8b9c1f5cc4c08330a3d773007993eadcd9a8009b85` | PASS |
| Linux x86 | 12909822816 | ELF32 i386 | `ed75f27d12c4` | `9f73315e24a8ec792b545fa2d283675d4c7e46d0fb703b3a69fd9d4773183dad` | PASS |
| Linux ARM64 | 12910352137 | ELF64 AArch64 | `908052e67c60` | `eff5005fbf7c0e29da8ac346fc614be7183a94b31bd827f0e90db775f526f52a` | PASS |
| macOS Intel | 12910632553 | Mach-O x86_64 | `908052e67c60` | `7a91509347474c99b86e141f5ee6a74089b5884cc62f5ec27d6ef41e6b231875` | PASS |
| macOS Apple Silicon | 12909918089 | Mach-O arm64 | `908052e67c60` | `485e63dd162d2d76f4a8a7fa709c40984f39d10d840086d4d871487f65bc49b8` | PASS |

### Critérios e pendências que impedem a release

- [x] Os oito jobs da matriz concluíram com sucesso e publicaram ZIPs distintos.
- [x] CRC ZIP, presença de binário/metadados, checksums e identificadores de commit conferidos independentemente nos oito artefatos.
- [x] Arquiteturas confirmadas por cabeçalhos PE (Windows), ELF (Linux) e Mach-O (macOS); Linux x86 é ELFCLASS32 / Intel 80386.
- [x] A release oficial existente continua sendo `app-v3.1.0-beta1`; a Beta 2 não recebeu tag ou release.
- [ ] **QA de execução real:** iniciar os binários nos sistemas/arquiteturas suportados, incluindo instalação WebKitGTK e demais bibliotecas Linux, operação Tauri e comportamento da interface.
- [ ] **QA com arquivos reais do The Sims 3:** Standard, Library, Save Game, CC Links CSV/XLSX, CC mesclado, exportação ZIP e falhas/interrupções; proteger os originais com backups.
- [ ] Revisão de compatibilidade/diagnóstico e revisão final de release na Etapa 7 antes de criar `app-v3.1.0-beta2`.

**Estado correto:** a *matriz de builds e a auditoria estática dos artefatos* estão concluídas e aprovadas. A *Etapa 6 como validação multiplataforma completa* permanece aberta até o QA funcional; sucesso de compilação e verificação binária não provam funcionamento em hardware real. A Beta 2 permanece na branch de desenvolvimento, sem atualização de `main` ou publicação.
