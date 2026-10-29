# Beta 2 — Etapa 5: regressão funcional e integridade

**Data:** 29/10/2026  
**Branch:** `beta/v3.1.0-beta2`  
**Base:** Beta 1 completa. **Nenhuma alteração no main ou release publicada.**

## Descoberta confirmada pela CI

Durante a execução inicial do teste de Library, `124` testes Rust passaram e **um falhou por panic** ao ler um arquivo DBPF truncado (12 bytes):

```text
library::tests::stage5_library_scans_real_dbpf_sims_and_lots_and_skips_invalid_files ... FAILED
thread panicked at sims3-core/src/dbpf.rs:111:23
range end index 36 out of range for slice of length 12
```

**Fonte:** [execução inicial 40896855305](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40896855305).

### Correção implementada

O parser compartilhado `sims3-core/src/dbpf.rs` agora verifica:
- cabeçalho mínimo de 96 bytes, antes de ler campos fixos;
- existência de intervalos de índice, com adição segura de offsets;
- limite de quantidade de entradas para evitar alocação descontrolada;
- intervalos de recursos DBPF antes de criar fatias de bytes.

Uma entrada com tamanho/índice inválido retorna erro em vez de interromper o processo por panic. O scanner da Library já ignorava resultados `Err` de `DBPF::new`; com essa proteção, continua processando arquivos válidos. **A apresentação de avisos por item descartado continua pendente, pois ainda é silenciosa.**

## Cobertura obrigatória acrescentada (dados sintéticos)

| Área | Teste | Verificação |
| --- | --- | --- |
| Library | `stage5_library_scans_real_dbpf_sims_and_lots_and_skips_invalid_files` | DBPFs gravados no disco para um Sim e um lote, com nomes acentuados; arquivos truncados não provocam panic nem criam itens falsos |
| Save Game | `stage5_save_games_parse_actual_meta_dbpf_and_survive_missing_metadata` | leitura real de `Meta.data` DBPF com família Unicode; backup corrompido mantém fallback seguro |
| CC Links CSV | `stage5_csv_refuses_ambiguous_edit_without_changing_original_bytes` | atualização ambígua bloqueada; bytes do catálogo não alterados |
| CC Links XLSX | `stage5_xlsx_refuses_ambiguous_edit_without_changing_original_bytes` | proteção equivalente sobre workbook XLSX verdadeiro |
| ZIP | `stage5_zip_nested_unicode_paths_roundtrip_without_dropped_packages` | estrutura aninhada e nomes Unicode, quantidade exata e bytes idênticos nos dois packages |
| DBPF core | `truncated_headers_return_errors_without_panicking` | comprimentos 0, 4, 12, 35, 67, 95 não provocam panic |
| DBPF core | `invalid_dbpf_index_offsets_and_counts_do_not_panic` | índice fora do arquivo e contagem malformada rejeitados |

O projeto continua executando suas suítes existentes de leitura de dependências CASP/FACE/BGEO/FBLN, skins/TONE, objetos MODL/MLOD/GEOM/TXTC, Sims3Pack, duplicatas, uso em saves e arquivos mesclados.

## Gates de CI

- **Workflow:** [Packer Beta 2 Stage 5 — Functional regression](https://github.com/MrDavidVeiga/S3CC-Packer/actions/workflows/packer-beta2-stage5-regression.yml).
- **Execução:** [40897729032](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40897729032) — consultar a conclusão diretamente no GitHub.
- **Build Windows x64:** [40897728958](https://github.com/MrDavidVeiga/S3CC-Packer/actions/runs/40897728958).
- Etapas obrigatórias: `npm ci`, `npm test`, `npm run build`, `cargo test --locked --workspace`, validação nominal dos cinco testes stage5 e teste direcionado de DBPF core.
- A verificação de identidade/frontend também é executada pela CI tradicional da branch.

**Os checks devem estar verdes antes de considerar a correção aprovada.** O simples registro deste documento não atesta sua aprovação.

## Pendências antes de release

1. **Dados reais do usuário (não fornecidos):** testar .package, .sim, .sims3pack, .dbc/.ebc, .sims3 e .sims3.backup; verificar thumbnails, nomes e CC mesclados.
2. **Falhas de leitura:** registrar itens corrompidos/ignorados em Standard e Library em vez de ignorá-los silenciosamente (pendência da Etapa 3).
3. **DBPF comprimido:** testar entradas RefPack inválidas; a API de descompressão preguiçosa também merece auditoria de panic.
4. **Exportações:** simular disco cheio, cancelamento e erros de permissões; registrar estados de rollback e ZIP incompleto.
5. **Desempenho:** medir tempo/memória com coleções pequenas e grandes sobre a Beta 1 e Beta 2; ainda **não há benchmarks comparativos confiáveis**.
6. **Aplicativo real:** testar no WebView2/Windows em PT/EN/ES com escala 100%/125%/150%.
7. **Multiplataforma:** os oito targets, especialmente Linux x86, ficam para a Etapa 6.

### Conclusão

Nesta rodada, a Etapa 5 adicionou **sete cenários automatizados**, expôs e corrigiu **um panic real do leitor DBPF** e tornou explícito o gate de regressão no GitHub Actions. Testes automatizados com dados sintéticos **não** substituem testes manuais com arquivos reais. A Beta 2 permanece em desenvolvimento e não pode ser publicada até cumprir os demais critérios.
