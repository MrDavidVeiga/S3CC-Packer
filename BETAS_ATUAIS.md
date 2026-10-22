# Veiga's S3CC Packer — convenção de betas v3.1.0

**Decisão de nomenclatura:** 22 de outubro de 2026.

As duas linhas de desenvolvimento do Packer passam a usar a mesma versão-base **v3.1.0**, diferenciadas por **Beta 1** e **Beta 2**. Elas são **implementações separadas** e não foram mescladas nesta alteração.

| Nome exibido no aplicativo | Branch de trabalho | Branch histórica preservada |
| --- | --- | --- |
| `Veiga's S3CC Packer v3.1.0 | Beta 1` | `beta/v3.1.0-beta1` | `release/v3.2.0-beta.1` |
| `Veiga's S3CC Packer v3.1.0 | Beta 2` | `beta/v3.1.0-beta2` | `release/v3.2.0` |

## Funcionalidades distintas

- **Beta 1:** núcleo do modo Standard do Packer — verificação, filtros, busca, seleção, extração de conteúdos CC e exportação; melhorias em CASP, FACE, objetos, SkinTone, Pattern e conteúdos mesclados.
- **Beta 2:** mantém o núcleo e acrescenta a interface unificada **Standard, Library, Save Game e CC Links**, leitura de Sims/lotes/saves, fontes auxiliares de CC, thumbnails, relatórios, catálogos de criadores e formatos adicionais de exportação.

## Versionamento e builds

- `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `Cargo.lock` e `src-tauri/tauri.conf.json` apontam para **3.1.0** em ambas as branches.
- O texto da janela diferencia **Beta 1 / Beta 2**. Os nomes dos oito artefatos portáteis incluem o sufixo `-v3.1.0-Beta1` ou `-v3.1.0-Beta2`.
- A publicação manual usa tags separadas: `app-v3.1.0-beta1` e `app-v3.1.0-beta2` para impedir colisões entre betas que compartilham a versão interna.
- **A versão interna e o identificador de instalação são compartilhados.** Testar instalações/bundles lado a lado exige cuidado, pois uma versão pode substituir a outra.
- **Não criar uma release pública automaticamente** por apenas alterar a versão; a publicação é manual.
- As branches antigas `release/v3.2.0-beta.1` e `release/v3.2.0` permanecem como histórico e não foram apagadas.
- As branches `release/v3.3.0` a `release/v3.7.0` **não foram renumeradas nem integradas** nesta mudança.
- Cada branch mantém seu próprio `CHANGELOG.md` e a camada de paridade `WINUI3_PARITY.md`.

## Política de continuidade

Trabalhar em `beta/v3.1.0-beta1` e `beta/v3.1.0-beta2` conforme o alvo desejado. Manter os recursos distintos até uma decisão explícita de integração, validando builds, regressões e o funcionamento com arquivos reais. Não utilizar a antiga numeração v3.2.0 como identificação da beta nova.
