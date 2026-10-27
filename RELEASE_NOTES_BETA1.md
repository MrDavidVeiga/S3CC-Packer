# Veiga's S3CC Packer v3.1.0 | Beta 1

**Pré-lançamento da edição Standard** — 27 de outubro de 2026

Esta Beta 1 reúne o fluxo Standard de verificação e empacotamento de CC do The Sims 3. A Beta 2 mantém em desenvolvimento separado Library, Save Game e CC Links.

## Novidades e ajustes
- Navegação simplificada: apenas **Standard**. Library e Save Game não são exibidos nem acessíveis pelo teclado.
- Correção das bordas externas do layout (outer wrap): os dois painéis usam cantos de 8 px, conforme a geometria Fluent/WinUI 3.
- Melhorias na leitura e exportação de CC mesclados: dependências FACE/BGEO/FBLN, OBJK/VPXY/MODL/MLOD/GEOM/TXTC, CASP, SkinTone/TONE e Patterns.
- Leitura de referências TGI em ambas as representações textuais (KEY e 0x).
- Evita cópias duplicadas de CC compartilhados por Sims, mantendo os rótulos de uso.
- Correções no relatório localizado e na suíte de regressão, com testes Rust e frontend exigidos no CI.
- Atualização dos passos GitHub Actions ao runtime Node 24.

## Plataformas / oito arquivos portáteis
- Windows: x64, x86, ARM64
- Linux: x64, x86, ARM64
- macOS: Intel (x86_64), Apple Silicon (ARM64)

Os arquivos ZIP de cada target incluem o executável. Consulte SHA256SUMS.txt para verificar a integridade após o download.

**Nota:** a aprovação automatizada não substitui os testes do aplicativo em cada sistema operacional, inclusive com arquivos .package/.dbc reais. As versões Beta 1 e Beta 2 compartilham a identificação de aplicativo e não devem ser instaladas simultaneamente sem verificar possíveis substituições.

Branch de origem: beta/v3.1.0-beta1. Histórico: release/v3.2.0-beta.1.
