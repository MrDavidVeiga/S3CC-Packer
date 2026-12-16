# Veiga's S3CC Packer V3.1.1

## Recursos
- **Standard:** verificação e extração de conteúdo personalizado, busca, filtros, seleção, exportação de packages individuais ou ZIP e prévias.
- **Library:** acesso a Sims, famílias e lotes, nomes e miniaturas, metadados e detecção de CC.
- **Save Game:** análise de saves, Sims e lotes, contexto de utilização de CC e fontes de recursos.
- **CC Links:** correspondência de catálogos de criadores e links, exportações Standard e Compact em vários formatos, relatórios de links ausentes.
- **Compatibilidade de recursos:** leitura de CASP, FACE/BGEO/FBLN, SkinTone/TONE, Pattern, objetos e cadeias VPXY/MODL/MLOD/GEOM/TXTC em packages mesclados.
- **Interface:** identidade Fluent/WinUI 3 no Tauri, multilíngue, com paridade de tipografia, botões, cabeçalhos, foco e estados com o Veiga's S3CC Splitter e o Veiga's S3CC Manager.

## Correções desta versão
- Popup de progresso com contador e botão **Cancelar** que para a verificação/exportação de verdade e remove zip parcial.
- Categoria pelo **ClothingType do CASP**, nunca pelo nome do arquivo: cabelo/maquiagem com "eye" no título não caem mais em Olhos.
- Geometria padronizada com Manager/Splitter: header, dropdown à esquerda, lupa e texto de busca, espaçamentos e botões de janela.
- Sidebar de pré-visualização sem a linha **Instance** repetida — o TGI já a contém.

## Downloads
Windows x64, x86 e ARM64; Linux x64, x86 e ARM64; macOS Intel e Apple Silicon. Cada pacote traz o executável portátil, e `SHA256SUMS.txt` lista os checksums.

Versão `3.1.1`, gerada a partir do `main`. Veja `CHANGELOG.md` para as mudanças e limitações conhecidas.
