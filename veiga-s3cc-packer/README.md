# veiga-s3cc-packer

Base inicial da nova interface do S3CC Packer usando **HTML + CSS + JavaScript** no frontend e **Tauri v2 + Rust** no backend.

## Estrutura

- `index.html` — markup da interface
- `src/style.css` — estilo do mockup
- `src/app.js` — estado da UI, i18n, dialogs, drag & drop e chamadas Tauri
- `src-tauri/` — commands Rust (`verify_ccs`, `export_ccs`, `zip_ccs`, `get_package_preview`)

## Como rodar

Na pasta `veiga-s3cc-packer`:

```bash
npm install
npm run tauri dev
```

## O que já está pronto

- UI baseada no mockup
- idiomas EN / ES / PT com fallback automático pelo sistema
- seletor de arquivo, pasta Mods e destino
- progresso de verificação
- lista com checkbox
- selecionar todos / nenhum
- limpar
- preview com thumb/nome/caminho
- commands Rust conectados à lógica principal de verificação/exportação/zip

## O que ainda falta conectar

- thumb real extraído do package em `get_package_preview`
- drag & drop nativo do Tauri para capturar o caminho real do arquivo solto
- refinamentos visuais e mensagens de erro na UI
