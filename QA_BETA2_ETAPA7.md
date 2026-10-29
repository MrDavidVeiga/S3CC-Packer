# Veiga's S3CC Packer v3.1.0 Beta 2 — QA pré-release (Etapa 7)

**Início:** 29/10/2026 · **Branch:** `beta/v3.1.0-beta2` · **Situação:** em andamento, release bloqueada.

## 1. Evidência disponível (não confundir com testes manuais)

| Evidência | Estado | Referência |
| --- | --- | --- |
| Matriz dos 7 targets usuais | PASS (CI) | [run 40901887521](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40901887521) |
| Linux i686 | PASS (CI, ELF32 real) | [run 40902542706](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40902542706) |
| ZIP, checksums, arquitetura PE/ELF/Mach-O e build info | PASS (8/8, estático) | [Relatório Etapa 6](RELATORIO_BETA2_ETAPA6.md) |
| Testes Rust/Node com fixtures sintéticas | PASS (CI anterior) | [Etapa 5](RELATORIO_BETA2_ETAPA5.md) |
| Abrir janela Windows x64 e Linux x64/x86 no runner | PASS (3/3 jobs `success`; janela e screenshot nos dois Linux) | [Run final 40910217778](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40910217778) |
| Usar arquivos reais do The Sims 3 | PENDING (requer amostras e QA humano) | Este documento |
| Abrir em instalações reais dos oito targets | PENDING | Este documento |

O teste de Linux x86 em Ubuntu 24.04 multiarch demonstra execução de um processo ELF32 com bibliotecas i386 **se aprovar**; não equivale a iniciar o aplicativo num sistema operacional Linux *inteiramente* de 32 bits. Janelas em Xvfb/runner também não substituem uso humano.

O workflow de runtime baixa **os executáveis já auditados**, valida commit, SHA-256 e arquitetura; abre o executável em ambiente gráfico e preserva logs/evidências. A existência de um processo e de janela não comprova o funcionamento das operações do aplicativo.

### Primeiras provas de runtime (29/10/2026)

- [Windows x64](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40909673708): process ID `3812`, janela `Veiga's S3CC Packer v3.1.0 | Beta 2`, handle `196798`; **PASS** para abertura de janela.
- [Linux i686](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40909673708): executável ELF32 carregou `libwebkit2gtk-4.1.so.0` i386, processo permaneceu ativo e janela 1280×800 foi mapeada; screenshot e logs preservados no artefato `Packer-Beta2-Linux-x86-runtime-evidence`. **PASS** de execução Linux 32-bit em userspace multiarch, não teste em instalação i386 nativa.
- **Run de runtime #40910217778 concluído com `success` nos três jobs**: Windows x64, Linux x64 e Linux i686 multiarch. O workflow baixa binários preexistentes e preserva artefatos de evidência.
- [Linux x64](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40910217778): Tauri em Ubuntu/Xvfb abriu a janela 1280×800 e permaneceu ativo; screenshot e logs no artefato `Packer-Beta2-Linux-x64-runtime-evidence`. **PASS** para abertura.
- **Falha corrigida na validação, não no executável:** a primeira rodada Linux x64 bloqueou antes do launch porque `BUILD_INFO.txt` Unix continha `\\n` literal no lugar de quebras de linha (metadado gerado com escaping incorreto). O workflow de runtime foi compatibilizado com o artefato histórico, e o gerador de artefatos Unix foi corrigido em `.github/workflows/portable.yml` no commit `583f03fd`. [Nova matriz 7 alvos](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40910016046) em validação; seus novos artefatos e metadados precisam de nova conferência antes da distribuição.
- As evidências verificam **abertura e renderização inicial** (Linux) e abertura da janela (Windows). Não representam aprovação de cliques, diálogos nativos, fluxos CC, salvamentos nem arquivo reais.

## 2. Matriz de abertura e interação real

Preencher **PASS / FAIL / SKIP / PENDING** e linkar evidências. Nenhuma arquitetura deve virar PASS somente por compilar.

| Target | Abertura real | UI funcional / pastas | Operações com arquivos reais |
| --- | --- | --- | --- |
| Windows x64 | PASS (runner Windows 2022; janela e título, não instalação do usuário) | PENDING | PENDING |
| Windows x86 | PENDING | PENDING | PENDING |
| Windows ARM64 | PENDING | PENDING | PENDING |
| Linux x64 | PASS (runner Ubuntu/Xvfb; janela e screenshot, não instalação do usuário) | PENDING | PENDING |
| Linux x86 | PASS (Ubuntu multiarch com libs i386/Xvfb; não SO Linux 32-bit nativo) | PENDING | PENDING |
| Linux ARM64 | PENDING | PENDING | PENDING |
| macOS Intel | PENDING | PENDING | PENDING |
| macOS Apple Silicon | PENDING | PENDING | PENDING |

Em cada sistema, conferir: início e fechamento sem crash, identificação `v3.1.0 | Beta 2`, idioma PT/EN/ES, tema, navegação por teclado, dimensões 820×620 e 1280×800, rolagem e legibilidade a 100%/125%/150% onde aplicável. No Linux, registrar bibliotecas/versão WebKitGTK; no Windows, versão do WebView2.

## 3. Roteiro por módulo (usar **cópias** e dados de teste)

### Standard
- [ ] Abrir pasta de Mods/Packages; confirmar `.package`, `.dbc`, `.ebc` e amostras `.sims3pack` suportadas pelo fluxo correspondente, sem extrapolar capacidades.
- [ ] Detectar CC simples e mesclado, recursos CASP/TONE/IMG/GEOM/TXTC quando aplicáveis; inspecionar nomes, contagens e miniaturas.
- [ ] Misturar um package válido e outro truncado/corrompido. Preservar resultados válidos e **registrar erro/aviso explícito de itens não processados**.
- [ ] Testar caminhos Unicode/acentuados e pastas profundas; nenhum arquivo original deve ser alterado.

### Library
- [ ] Localizar `Documents/Electronic Arts/Os Sims 3`, `The Sims 3` e OneDrive redirecionado sem renomear pastas.
- [ ] Listar Sims em `SavedSims` e lotes em `Library`; comparar contagem, nomes e miniaturas com fontes.
- [ ] Misturar DBPF normal, truncado e inacessível; sem crash e sem anunciar análise completa quando um item foi ignorado.

### Save Game
- [ ] Carregar `.sims3`, `.sims3.backup` e `Meta.data` reais em cópias isoladas.
- [ ] Conferir nome de família/mundo, fallback de metadados e integridade em casos de backup incompleto.
- [ ] Confirmar que verificações/leitura não alteraram os saves originais (hashes antes/depois).

### CC Links (CSV/XLSX)
- [ ] Identificar CC correspondente no CSV e XLSX; exportar links e validar correspondência por item.
- [ ] Reordenar/inserir linhas depois da identificação: jamais editar linha errada.
- [ ] Duplicar nomes de arquivos: impedir gravação ambígua e preservar bytes do catálogo.
- [ ] Simular erro de gravação, arquivo bloqueado, permissões insuficientes; conferir backup, mensagem correta e limpeza de temporários.
- [ ] Testar cabeçalho XLSX após linhas introdutórias; registrar resultado explicitamente (risco P2 conhecido).

### ZIP/exportação e recuperação
- [ ] Exportar árvore com subpastas e nomes Unicode; inspecionar quantidade e SHA-256 dos packages no ZIP.
- [ ] Testar destino já existente, sem substituir arquivo não autorizado.
- [ ] Simular falha/interrupção, diretório inacessível e, quando seguro, baixo espaço em volume temporário descartável.
- [ ] Validar limpeza do staging e ausência de ZIP final parcial; repetir exportação.

## 4. Evidência para cada caso

Registrar: **data, sistema operacional/arquitetura, commit/build SHA, tipo de arquivo de entrada, passos, esperado, observado, PASS/FAIL/SKIP, logs e screenshot**. Se SKIP, escrever o motivo (ambiente/fixture ausente), nunca contabilizar como PASS. Arquivos reais, saves pessoais e CC de terceiros **não devem ser anexados a CI pública**, publicados no repositório ou incluídos em screenshots sem cuidado com dados privados.

Checklist mínimo de segurança:
- [ ] Criar cópia dos originais e registrar hash SHA-256 antes dos testes.
- [ ] Testar exclusivamente na cópia, em pasta temporária; não renomear/apagar a instalação do jogo.
- [ ] Comparar hashes originais depois de cada operação; nenhum processamento destrutivo implícito.
- [ ] Guardar logs/screenshot úteis sem incorporar CC privado.
- [ ] Reproduzir e corrigir falhas críticas antes de desbloquear a release.

## 6. Correção diagnósticos Standard/Library — 29/10/2026 (validação em curso)

- Implementado `ScanDiagnostics` limitado a 200 ocorrências detalhadas por varredura, mantendo `scannedFiles`, `failedFiles`, `issues` (origem, caminho e motivo) e `omittedIssues` quando o limite é excedido.
- Library: falhas de metadados, leitura, índices DBPF inválidos e enumeração de pastas agora retornam diagnóstico sem remover os itens válidos. Um DBPF estruturalmente válido, mas sem recursos de Sim/família/lote, continua corretamente classificado como não pertencente à Library, e não como arquivo corrompido.
- Standard: nos modos normal, SavedSim e Organize by Usage, erros de abertura/DBPF de `.package`, `.dbc`, `.ebc` e `.sims3pack` são contabilizados. Falhas em caminhada de diretórios são expostas em vez de descartadas. Anexos de thumbnail não-DBPF dentro do Sims3Pack não geram falso positivo.
- Interface: Standard e Library ganharam painel expansível com quantidade de falhas e caminhos/motivos, com títulos PT/EN/ES. Mensagens são preenchidas com `textContent` (sem inserir HTML de nomes de arquivos).
- Testes: `stage7_standard_scan_reports_corruption_without_losing_valid_cc`, `stage7_downloads_reports_invalid_payload_without_flagging_thumbnail`, teste DBPF real da Library (agora conferindo os dois arquivos inválidos) e `scan_errors_are_counted_and_bounded_without_reading_user_files`.
- **Critério pendente:** obter PASS da suite Rust na branch com estas correções; depois validar com arquivos reais em cópias. Só então classificar o bloqueio P1 de diagnósticos como resolvido.

## 7. Integridade CC Links e ZIP — 29/10/2026 (CI aprovada)

**Alterações feitas na branch, não na release:**

- **CSV/XLSX com prólogo:** localizar cabeçalho completo `Creator / File Name / URL` depois de títulos/notas, preservando linha absoluta real no `catalog_row`. Catálogos sem cabeçalho continuam incluindo a primeira linha de dados. Na edição, selecionar a linha pelo nome normalizado inequívoco, e não pela posição antiga.
- **Backup de catálogo:** criar arquivo com identificador de nanossegundos, processo e tentativa, usando `create_new` para evitar sobrescrever backup pré-existente em salvamentos simultâneos. Exigir gravação e `sync_all`; se falhar, remover backup parcial. O original permanece disponível.
- **ZIP:** teste com falha determinística **após a gravação de uma entrada**. A exportação não pode aparecer finalizada, o arquivo temporário deve ser removido, os arquivos-fontes permanecem byte a byte idênticos e nova tentativa deve conseguir criar ZIP íntegro.
- **CI dedicada:** agora exige explicitamente sete testes `stage7_*` (diagnósticos, cabeçalhos CSV/XLSX, backups e recuperação de ZIP), além de toda a suíte Rust/Node existente.

**Limites:** o teste de falha injetada não reproduz exaustivamente disco cheio, desligamento abrupto, arquivos bloqueados em rede ou todas as políticas de permissões de cada SO. A execução com arquivos reais e os casos físicos continuam pendentes.

**Estado:** [workflow de integridade #40919456074](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40919456074) concluído com **success** (suite Rust integral e sete testes Stage 7 obrigatórios). O build Windows x64 de mesma revisão está no [workflow #40919455970](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40919455970), sujeito a conclusão independente. Testes físicos com catálogos reais, disco cheio e operações manuais permanecem pendentes.

## 5. Bloqueios conhecidos e regra de publicação

- **P1 — CI aprovada, QA real pendente:** Standard/Library agora coletam e exibem diagnósticos de leitura/DBPF; a regressão Rust passou, mas o comportamento com instalações reais ainda precisa ser confirmado.
- **P2 — correção testada em CI:** títulos e notas acima do cabeçalho CSV/XLSX agora são tratados corretamente, com teste sintético aprovado; catálogos reais diversos ainda exigem QA.
- **PENDENTE:** testes reais de GUI nas arquiteturas restantes; macOS e ARM64 ainda sem evidência de janela/fluxos reais.
- **PENDENTE:** comportamento com disco cheio, interrupções, permissões e regressão de performance comparada.

**Gate para Etapa 7/release:** somente marcar pronto após finalizar testes automatizados, não haver falha crítica de integridade/perda de dados, resolver os bloqueios de alto risco, concluir QA funcional com registros verificáveis e revisar README/CHANGELOG. Até lá, manter `main`, tag `app-v3.1.0-beta1` e release oficial **inalterados**.
