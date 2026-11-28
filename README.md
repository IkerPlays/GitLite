# GitLite

Navegador ligero centrado en GitHub, hecho con **Tauri 2** (Rust). Usa el WebView2 que ya trae Windows, así que no lleva un Chromium propio: el instalador es pequeño y el consumo de RAM es bajo.

## Características

- **Passkeys / llaves de acceso**: WebAuthn funciona con Windows Hello y llaves de seguridad (YubiKey, etc.) gracias a WebView2. La sesión persiste entre reinicios.
- **Poca RAM**: solo las 2 pestañas más recientes mantienen su webview viva; el resto se descartan y se recargan al volver a ellas (`MAX_LIVE` en `src-tauri/src/main.rs`). Además se limitan los procesos de renderer y el heap de JS.
- **Sesión persistente**: las pestañas que tenías abiertas se restauran al volver a abrir GitLite, como en Opera GX.
- **Nueva pestaña propia**: al pulsar `+` o `Ctrl+T` se abre una página local con buscador y accesos rápidos (Inicio, Notificaciones, Pull requests, Issues, Explorar, Contraseñas) — ya no te manda directo a github.com cada vez.
- **Barra de direcciones inteligente**: URL, `owner/repo` o texto (busca en GitHub).
- **Pestañas**, atrás/adelante/recargar/inicio. Atajos con el foco en la barra superior: `Ctrl+T`, `Ctrl+W`, `Ctrl+L`, `Ctrl+Tab`, `F5`, `Alt+←/→`.
- **Gestor de contraseñas** (botón 🔑): importa el CSV que exportan Chrome y Opera GX
  (`chrome://settings/passwords` / `opera://settings/passwords` → Exportar contraseñas) y
  autorrellena el login de **cualquier web**, no solo GitHub. Se guardan cifradas en disco con
  **DPAPI** (`CryptProtectData`), ligadas a la cuenta de Windows del usuario — igual que hace
  Chrome — y nunca salen del equipo. También se pueden añadir a mano.
- **Autoupdater**: cada build en GitHub Actions publica un Release firmado. GitLite comprueba en
  segundo plano al abrirse si hay una versión nueva, la descarga, la verifica (firma Ed25519/
  minisign) y se reinicia solo. Tras reiniciar, se abre una pestaña "Novedades" con lo que ha
  cambiado.
- Sin Node ni bundler: la interfaz es HTML/CSS/JS plano.

## Compilar para Windows y publicar un Release (GitHub Actions)

El workflow `.github/workflows/build-windows.yml` se lanza **en cada push a `main`** (o a mano
con **Actions → Build & Release (Windows) → Run workflow**). En cada ejecución:

1. Le asigna al build una versión única y creciente (`0.1.<nº de build>`), necesaria para que el
   autoupdater detecte que hay algo nuevo.
2. Compila, y firma los instaladores con la clave privada del updater.
3. Publica un **Release** en GitHub con el instalador NSIS y el `latest.json` que consulta el
   autoupdater (`.../releases/latest/download/latest.json`).

### Configuración necesaria (una sola vez)

El workflow firma cada build con una clave Ed25519 (formato minisign) para que el autoupdater
pueda verificar que el update es legítimo antes de instalarlo. Hay que darle al repo dos secretos
en **Settings → Secrets and variables → Actions → New repository secret**:

- `TAURI_SIGNING_PRIVATE_KEY`: la clave privada generada (ver más abajo).
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: la contraseña de esa clave (vacía si se generó sin una).

La clave pública correspondiente ya está en `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`).

Si quieres generar tu propio par de claves (por ejemplo, para rotarlas):

```bash
cargo install tauri-cli --version "^2" --locked
cargo tauri signer generate -w gitlite_updater.key
```

Copia el contenido de `gitlite_updater.key` al secreto `TAURI_SIGNING_PRIVATE_KEY`, y pega la
clave pública (`gitlite_updater.key.pub`) en `plugins.updater.pubkey` dentro de
`src-tauri/tauri.conf.json`.

## Desarrollo local

```bash
cargo install tauri-cli --version "^2" --locked
cargo tauri icon app-icon.png   # genera src-tauri/icons
cargo tauri dev
```
