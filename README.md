# GitLite

Navegador ligero centrado en GitHub, hecho con **Tauri 2** (Rust). Usa el WebView2 que ya trae Windows, así que no lleva un Chromium propio: el instalador es pequeño y el consumo de RAM es bajo.

## Características

- **Passkeys / llaves de acceso**: WebAuthn funciona con Windows Hello y llaves de seguridad (YubiKey, etc.) gracias a WebView2. La sesión persiste entre reinicios.
- **Poca RAM**: solo las 2 pestañas más recientes mantienen su webview viva; el resto se descartan y se recargan al volver a ellas (`MAX_LIVE` en `src-tauri/src/main.rs`). Además se limitan los procesos de renderer y el heap de JS.
- **Barra de direcciones inteligente**: URL, `owner/repo` o texto (busca en GitHub).
- **Pestañas**, atrás/adelante/recargar/inicio. Atajos con el foco en la barra superior: `Ctrl+T`, `Ctrl+W`, `Ctrl+L`, `Ctrl+Tab`, `F5`, `Alt+←/→`.
- **Gestor de contraseñas** (botón 🔑): importa el CSV que exportan Chrome y Opera GX
  (`chrome://settings/passwords` / `opera://settings/passwords` → Exportar contraseñas),
  se queda solo con las de `github.com` y autorrellena el formulario de login. Se guardan
  cifradas en disco con **DPAPI** (`CryptProtectData`), ligadas a la cuenta de Windows del
  usuario — igual que hace Chrome — y nunca salen del equipo. También se pueden añadir a mano.
- Sin Node ni bundler: la interfaz es HTML/CSS/JS plano.

## Compilar para Windows (GitHub Actions)

El workflow `.github/workflows/build-windows.yml` genera:

- `GitLite-portable.exe` (necesita el runtime WebView2, ya incluido en Windows 11 y Windows 10 actualizado)
- instalador NSIS (`GitLite_*_x64-setup.exe`, instala sin permisos de administrador)

Se lanza con **Actions → Build Windows → Run workflow**, o al subir una etiqueta (`git tag v0.1.0 && git push --tags`), que además publica un Release con los archivos.

## Desarrollo local

```bash
cargo install tauri-cli --version "^2" --locked
cargo tauri icon app-icon.png   # genera src-tauri/icons
cargo tauri dev
```
