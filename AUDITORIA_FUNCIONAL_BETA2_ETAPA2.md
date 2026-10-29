# Auditoria funcional — Packer v3.1.0 Beta 2 | Etapa 2

**Data:** 29/10/2026
**Branch auditada:** `beta/v3.1.0-beta2`
**Commit congelado da auditoria:** `61e10b69a39747257e7c58110fcb4afedad4c4e7`
**Base:** Beta 1 completa do `main`.
**Modalidade:** inspeção estática de código e testes, confrontada com CI já concluída. **Nenhuma alteração funcional ou arquivo de usuário foi realizada.**

## Síntese executiva

- Os quatro módulos **Standard, Library, Save Game e CC Links** permanecem implementados nesta Beta 2. A preparação da etapa 1 alterou apenas nove arquivos de identidade, documentação, testes e workflows em relação ao `main`; nenhum módulo funcional foi substituído.
- O workflow Windows x64 da Beta 2 [terminou com sucesso](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40872496863) e o workflow [identidade/frontend também](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40872496753). **Build bem-sucedido não equivale a validação manual dos fluxos.**
- O repositório contém testes de extração de CASP, FACE/BGEO/FBLN, objetos OBJK/VPXY/MODL/MLOD/GEOM/TXTC, SkinTone/TONE, Patterns, Sims/saves, nomes LDES/SIME, prioritização de fontes e CC Links. Alguns testes com arquivos reais são opcionais e encerram sem executar as verificações quando faltam variáveis `VEIGA_TEST_*`.
- Foram identificados **1 risco alto (P0), 6 prioridades P1 e 2 pontos P2**. São achados sustentados pela implementação; seus efeitos ainda precisam ser reproduzidos com fixtures e testes na aplicação. Nenhum arquivo real do usuário foi fornecido nesta etapa.

## Achados priorizados

### P0-01 — CC Links: atualização pode atingir a linha errada se o catálogo mudou
**Situação:** risco confirmado por leitura do fluxo; reprodução automatizada pendente.
**Código:** [veiga-s3cc-packer/src-tauri/src/cc_links.rs:836](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/cc_links.rs#L836) e [veiga-s3cc-packer/src-tauri/src/cc_links.rs:1037](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/cc_links.rs#L1037).

O `catalog_row` vem da identificação inicial; ao salvar, as rotinas CSV/XLSX usam essa posição sem conferir que o nome/identidade da linha atual ainda coincide com o item escolhido. Se um usuário ordenar, inserir ou excluir linhas no catálogo fora do Packer entre identificar e salvar, é possível atualizar outra entrada. Para CSV, a posição ainda passa por `saturating_sub(1)`; para XLSX, ela é aplicada diretamente. As rotinas recarregam o arquivo, mas não reconciliam essa identidade.

**Teste de reprodução:** identificar CC A na linha 2; inserir/mover B para a linha 2; salvar A; verificar que o Packer não substitui B e solicita remapeamento. Repetir CSV e XLSX, inclusive com nomes duplicados.
**Aceitação:** validar ID/nome da linha antes da escrita, reidentificar por chave inequívoca, detectar alterações concorrentes e cancelar em caso de ambiguidade. Criar testes dedicados.

### P1-01 — CC Links: recuperação do backup não verifica sucesso
**Código:** [veiga-s3cc-packer/src-tauri/src/cc_links.rs:1171](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/cc_links.rs#L1171).

Na falha de gravação, a rotina executa `let _ = std::fs::copy(&backup, &path)` e emite “The original catalog was restored from backup.” independentemente do retorno. Se a restauração também falhar, a mensagem será incorreta.

**Teste:** simular falha de gravação e de restauração (permissões ou falha injetada).
**Aceitação:** verificar o resultado da restauração, preservar backup, relatar os dois erros distintamente e não prometer recuperação não comprovada.

### P1-02 — CC Links: substituição de CSV/XLSX não é atômica
**Código:** [veiga-s3cc-packer/src-tauri/src/cc_links.rs:865](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/cc_links.rs#L865) (CSV), [veiga-s3cc-packer/src-tauri/src/cc_links.rs:1060](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/cc_links.rs#L1060) (XLSX).

Os catálogos são preparados em arquivo temporário e validados, o que é positivo, mas a etapa final usa `std::fs::copy(&temp, path)`. Uma interrupção durante a cópia pode deixar o destino parcialmente substituído. O backup reduz o dano recuperável, mas não garante restauração após encerramento inesperado.

**Teste:** falha injetada na fase de substituição e reabertura do catálogo/backup.
**Aceitação:** estratégia de substituição mais segura no mesmo volume, preservação do original/backup e testes de recuperação.

### P1-03 — Standard/exportação: ZIP pode omitir arquivos sem sinalizar erro da caminhada
**Código:** [veiga-s3cc-packer/src-tauri/src/commands.rs:7100](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/commands.rs#L7100).

`zip_tree` usa `WalkDir` seguido de `filter_map(|entry| entry.ok())`. Erros ao percorrer subdiretórios são descartados e o ZIP ainda pode finalizar com sucesso, silenciosamente sem algum arquivo.

**Teste:** diretório de exportação com subpasta inacessível/erro de enumeração.
**Aceitação:** falha explícita com caminho afetado e não apresentar ZIP incompleto como concluído.

### P1-04 — Standard/ZIP: limpeza e escrita parcial em caso de falha
**Código:** [veiga-s3cc-packer/src-tauri/src/commands.rs:7178](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/commands.rs#L7178) e [veiga-s3cc-packer/src-tauri/src/commands.rs:7677](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/commands.rs#L7677).

`temporary_output_root` nomeia a área de staging pelo horário em milissegundos. `zip_ccs_inner` só chama `remove_dir_all` depois de todas as etapas retornarem sucesso; falhas intermediárias podem deixar a pasta temporária. O ZIP final também é criado diretamente, sem commit atômico: uma falha pode manter arquivo parcial no destino.

**Teste:** falha injetada na clonagem, na escrita do ZIP e execuções simultâneas.
**Aceitação:** staging único por operação, limpeza garantida (RAII/escopo) e ZIP escrito em arquivo temporário e movido apenas após conclusão.

### P1-05 — Library: arquivos ilegíveis/corrompidos são ignorados sem diagnóstico
**Código:** [veiga-s3cc-packer/src-tauri/src/library.rs:492](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/library.rs#L492) e [veiga-s3cc-packer/src-tauri/src/library.rs:567](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/library.rs#L567).

`read_library_file` retorna `Option` e converte erros de `metadata`, leitura e DBPF inválido em `None`; `scan_dir_files` só adiciona itens retornados, sem estatística/aviso de arquivos não processados. Também usa `read_dir.flatten()`, que ignora alguns erros de iteração.

**Teste:** Library com um arquivo válido e outro DBPF truncado/inacessível.
**Aceitação:** manter itens válidos, mas mostrar contagem de ignorados e motivos, sem fazer a interface falhar inteira.

### P1-06 — Verificação Standard: arquivos de fontes inacessíveis são ignorados
**Código:** [veiga-s3cc-packer/src-tauri/src/commands.rs:6481](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/commands.rs#L6481) e [veiga-s3cc-packer/src-tauri/src/commands.rs:7251](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/commands.rs#L7251).

`scan_package_container` retorna silenciosamente em erro de leitura/DBPF. Varreduras em Mods, Downloads, DCBackup e DCCache descartam erros do `WalkDir`. A ausência de diagnósticos pode confundir “CC não encontrado” com “fonte inacessível ou inválida”.

**Teste:** um CC existente em pacote inacessível ou corrompido, com outro pacote válido.
**Aceitação:** resultados parciais mantidos, contadores de sucesso/ignorado/erro por fonte e aviso na UI, sem falsamente afirmar que a análise foi completa.

### P2-01 — CC Links XLSX: cabeçalho é suposto na primeira linha não vazia
**Código:** [veiga-s3cc-packer/src-tauri/src/cc_links.rs:996](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/cc_links.rs#L996).

O leitor de layout usa a primeira linha não vazia como cabeçalho. Planilhas com título, notas ou linhas introdutórias antes de `Creator / File name / URL` podem perder a detecção e não mapear as colunas corretamente.

**Teste:** workbook com título na primeira linha e cabeçalhos reais abaixo; testar leitura, atualização de `Type` e `Tumblr Handle`.
**Aceitação:** localizar a linha que satisfaz o esquema de cabeçalho ou informar layout não compatível.

### P2-02 — Testes de integração reais não são obrigatórios no CI
**Código:** [veiga-s3cc-packer/src-tauri/src/commands.rs:9281](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/commands.rs#L9281), [veiga-s3cc-packer/src-tauri/src/commands.rs:9370](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/commands.rs#L9370) e [veiga-s3cc-packer/src-tauri/src/commands.rs:9568](https://github.com/MrDavidVeiga/S3CC-Packer/blob/61e10b69a39747257e7c58110fcb4afedad4c4e7/veiga-s3cc-packer/src-tauri/src/commands.rs#L9568).

Parte dos testes com .sim/.sims3pack/Library/mods reais depende de `VEIGA_TEST_*`. Se não estiverem definidos, os testes retornam sem exercitar o cenário. A suíte compilada/verde, portanto, **não comprova** que todos esses formatos foram testados com dados reais.

**Teste:** fixture anonimizada/redistribuível por formato e registro expresso do que não rodou.
**Aceitação:** suíte CI com fixtures sintéticas obrigatórias e execução manual específica com dados reais; estados **PASS/FAIL/SKIP** registrados.

## Revisão por módulo

| Módulo | Evidência positiva | Risco residual | Prioridade |
| --- | --- | --- | --- |
| Standard | Testes de deduplicação, .package/.dbc/.ebc, Sims3Pack e clones de CASP, FACE, SkinTone, Pattern e objetos | Resultados parciais silenciosos; ZIP omitido/temporário | P1 |
| Library | Testes de LDES/SIME, Unicode, Store localizado, miniaturas e inclusão de fonte .sim/.package | Arquivos com erro são descartados sem aviso por item | P1 |
| Save Game | Testes de Meta.data, mundo/família, SIMO, contextos de uso e CC compartilhado | Cobertura obrigatória com saves reais ausente | P2 |
| CC Links | Testes de CSV, cabeçalhos PT/EN/ES, URL, correspondências, exportação HTML e formatos Compact/Standard | Referência de linha obsoleta e garantia de restauração | **P0** |

## Matriz de entradas e testes exigidos para aceitar a Beta 2

1. **Standard:** .sim com/sem manifesto; .package válido e DBPF truncado; .sims3pack unitário/múltiplo; recursos em .dbc/.ebc; arquivo mesclado com CASP, FACE/BGEO/FBLN, TONE, Pattern e objeto com dependências. Verificar recursos de saída TGI e extração isolada.
2. **Prioridade de fontes:** repetir CC em Mods/Packages, Downloads, DCBackup e DCCache, com versões distintas de recursos auxiliares. Não suprimir itens distintos por engano.
3. **Library:** Sim, Household, Household+Lot, Lot, nomes Unicode, miniatura interna/externa, pacotes inválidos e diretórios inacessíveis.
4. **Save Game:** .sims3 e .sims3.backup, múltiplos .nhd, Meta.data incompleto, inventário, CC de dois Sims, NPCs e lotes comunitários/residenciais, com uso/organização consistente.
5. **CC Links:** CSV/XLSX editáveis, XLS/XLSB/ODS de leitura, cabeçalhos multilíngues/fora da primeira linha, mudança concorrente de catálogo, ambiguidades e restauração sob falha.
6. **Exportação:** copiar, clonar e ZIP; nomes duplicados, caminhos longos/Unicode, destino com pouco espaço, falha de leitura de arquivo e cancelamento/interrupção.
7. **Plataformas:** Windows x64 aprovado para build automatizado desta branch; as demais arquiteturas **ainda não foram validadas nesta etapa**. Não confundir com sete artefatos da Beta 1 oficial.

## Critérios de encerramento da etapa 2

- [x] Inventário e leitura dos quatro módulos.
- [x] Revisão estática dos formatos principais e testes existentes.
- [x] Identificação de achados priorizados com links para o código.
- [x] Verificação dos resultados de CI existentes para a branch.
- [ ] Reprodução em fixtures/ambiente real dos achados.
- [ ] Benchmarks de desempenho por tamanho de biblioteca.
- [ ] Testes de compatibilidade real no Windows com .package e saves do usuário.

**Decisão:** encerrar a auditoria **estática** da Etapa 2 e iniciar correções em branch de desenvolvimento na próxima etapa, começando pelo **P0-01**. O relatório não aprova a Beta 2 para release. Nenhum dos riscos listados foi corrigido por esta auditoria.
