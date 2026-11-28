#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod session;
mod vault;

use std::sync::Mutex;

use serde::Serialize;
use tauri::webview::WebviewBuilder;
use tauri::window::WindowBuilder;
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, State, Url, WebviewUrl, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_updater::UpdaterExt;
use vault::CredentialInfo;

const HOME: &str = "https://github.com";
/// Pseudo-URL que abre la página local de gestión de contraseñas en vez de
/// cargar una web externa.
const PASSWORDS_URL: &str = "gitlite://passwords";
/// Pseudo-URL de "nueva pestaña": buscador + accesos rápidos, sin cargar GitHub.
const NEWTAB_URL: &str = "gitlite://newtab";
/// Pseudo-URL que muestra las novedades justo después de una autoactualización.
const WHATSNEW_URL: &str = "gitlite://whatsnew";

/// Pseudo-URL -> página local que debe cargar esa pestaña, o `None` si es una
/// URL externa normal.
fn local_page(url: &str) -> Option<&'static str> {
    match url {
        PASSWORDS_URL => Some("passwords.html"),
        NEWTAB_URL => Some("newtab.html"),
        WHATSNEW_URL => Some("whatsnew.html"),
        _ => None,
    }
}

/// Altura (px lógicos) de la barra superior: pestañas + barra de direcciones.
const TOP_H: f64 = 82.0;
/// Máximo de pestañas con webview viva. El resto se "descartan" (se libera su RAM)
/// y se recargan al volver a ellas.
const MAX_LIVE: usize = 2;

/// Argumentos de WebView2. TODAS las webviews de la app deben usar los mismos.
/// Se mantienen los de Tauri por defecto y se limita el nº de procesos y el heap de JS.
#[cfg(windows)]
const WV2_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
--renderer-process-limit=2 --js-flags=--max-old-space-size=384 --disable-background-networking";

#[derive(Clone, Serialize)]
struct Tab {
    id: u32,
    url: String,
    title: String,
    live: bool,
    #[serde(skip)]
    last_used: u64,
}

struct Inner {
    tabs: Vec<Tab>,
    active: u32,
    next_id: u32,
    tick: u64,
    /// Última sesión (urls + pestaña activa) ya escrita en disco, para no
    /// reescribir el archivo en cada sondeo si no ha cambiado nada.
    last_saved: String,
}

struct Browser(Mutex<Inner>);

#[derive(Serialize)]
struct Snapshot {
    tabs: Vec<Tab>,
    active: u32,
}

type Res = Result<Snapshot, String>;

fn label(id: u32) -> String {
    format!("tab-{id}")
}

fn title_for(url: &str) -> String {
    match url {
        PASSWORDS_URL => return "Contraseñas".into(),
        NEWTAB_URL => return "Nueva pestaña".into(),
        WHATSNEW_URL => return "Novedades".into(),
        _ => {}
    }
    let Ok(u) = Url::parse(url) else {
        return "Nueva pestaña".into();
    };
    let host = u.host_str().unwrap_or("").trim_start_matches("www.").to_string();
    if host == "github.com" {
        let segs: Vec<&str> = u
            .path_segments()
            .map(|s| s.filter(|x| !x.is_empty()).take(2).collect())
            .unwrap_or_default();
        return match segs.len() {
            0 => "GitHub".into(),
            1 => segs[0].to_string(),
            _ => format!("{}/{}", segs[0], segs[1]),
        };
    }
    if host.is_empty() {
        "Nueva pestaña".into()
    } else {
        host
    }
}

/// URL, "owner/repo" o texto de búsqueda -> URL final.
fn normalize(input: &str) -> String {
    let s = input.trim();
    if s.is_empty() {
        return HOME.into();
    }
    if local_page(s).is_some() {
        return s.into();
    }
    if s.starts_with("http://") || s.starts_with("https://") {
        return s.into();
    }
    let no_space = !s.contains(' ');
    // owner/repo
    if no_space && s.matches('/').count() == 1 && !s.starts_with('/') && !s.ends_with('/') {
        let first = s.split('/').next().unwrap_or("");
        if !first.contains('.') && !first.contains(':') {
            return format!("https://github.com/{s}");
        }
    }
    // dominio o localhost
    if no_space && (s.contains('.') || s.starts_with("localhost")) {
        return format!("https://{s}");
    }
    // búsqueda en GitHub
    Url::parse_with_params("https://github.com/search", [("q", s)])
        .map(|u| u.to_string())
        .unwrap_or_else(|_| HOME.into())
}

fn layout(app: &AppHandle) {
    let Some(win) = app.get_window("main") else { return };
    let (Ok(size), Ok(scale)) = (win.inner_size(), win.scale_factor()) else { return };
    let w = size.width as f64 / scale;
    let h = size.height as f64 / scale;
    if let Some(ui) = app.get_webview("ui") {
        let _ = ui.set_position(LogicalPosition::new(0.0, 0.0));
        let _ = ui.set_size(LogicalSize::new(w, TOP_H));
    }
    for (name, wv) in app.webviews() {
        if name.starts_with("tab-") {
            let _ = wv.set_position(LogicalPosition::new(0.0, TOP_H));
            let _ = wv.set_size(LogicalSize::new(w, (h - TOP_H).max(1.0)));
        }
    }
}

fn spawn(app: &AppHandle, id: u32, url: &str) -> tauri::Result<()> {
    let win = app.get_window("main").ok_or(tauri::Error::WindowNotFound)?;
    let size = win.inner_size()?;
    let scale = win.scale_factor()?;
    let (w, h) = (size.width as f64 / scale, size.height as f64 / scale);

    let builder = if let Some(page) = local_page(url) {
        WebviewBuilder::new(label(id), WebviewUrl::App(page.into()))
    } else {
        let parsed: Url = url.parse().unwrap_or_else(|_| HOME.parse().unwrap());
        WebviewBuilder::new(label(id), WebviewUrl::External(parsed))
            .on_navigation(|u| matches!(u.scheme(), "http" | "https" | "about" | "blob" | "data"))
    };
    #[cfg(windows)]
    let builder = builder.additional_browser_args(WV2_ARGS);

    win.add_child(
        builder,
        LogicalPosition::new(0.0, TOP_H),
        LogicalSize::new(w, (h - TOP_H).max(1.0)),
    )?;
    Ok(())
}

/// Sincroniza la URL real (incluye cambios por pushState de GitHub/Turbo).
fn sync_url(app: &AppHandle, tab: &mut Tab) {
    if local_page(&tab.url).is_some() {
        return;
    }
    if let Some(wv) = app.get_webview(&label(tab.id)) {
        if let Ok(u) = wv.url() {
            let s = u.to_string();
            if s != "about:blank" && s != tab.url {
                tab.title = title_for(&s);
                tab.url = s;
            }
        }
    }
}

fn discard(app: &AppHandle, inner: &mut Inner, id: u32) {
    if let Some(tab) = inner.tabs.iter_mut().find(|t| t.id == id) {
        sync_url(app, tab);
        tab.live = false;
    }
    if let Some(wv) = app.get_webview(&label(id)) {
        let _ = wv.close();
    }
}

fn enforce_limit(app: &AppHandle, inner: &mut Inner) {
    loop {
        let live = inner.tabs.iter().filter(|t| t.live).count();
        if live <= MAX_LIVE {
            break;
        }
        let victim = inner
            .tabs
            .iter()
            .filter(|t| t.live && t.id != inner.active)
            .min_by_key(|t| t.last_used)
            .map(|t| t.id);
        match victim {
            Some(v) => discard(app, inner, v),
            None => break,
        }
    }
}

fn activate(app: &AppHandle, inner: &mut Inner, id: u32) {
    if inner.active != id {
        if let Some(old) = inner.tabs.iter_mut().find(|t| t.id == inner.active) {
            sync_url(app, old);
        }
        if let Some(wv) = app.get_webview(&label(inner.active)) {
            let _ = wv.hide();
        }
    }
    inner.active = id;
    inner.tick += 1;
    let tick = inner.tick;

    let Some(idx) = inner.tabs.iter().position(|t| t.id == id) else { return };
    match app.get_webview(&label(id)) {
        Some(wv) => {
            let _ = wv.show();
            let _ = wv.set_focus();
        }
        None => {
            let url = inner.tabs[idx].url.clone();
            let _ = spawn(app, id, &url);
        }
    }
    inner.tabs[idx].live = true;
    inner.tabs[idx].last_used = tick;
    layout(app);
    enforce_limit(app, inner);
}

fn snap(app: &AppHandle, inner: &mut Inner) -> Snapshot {
    let active = inner.active;
    if let Some(t) = inner.tabs.iter_mut().find(|t| t.id == active) {
        sync_url(app, t);
    }
    save_session(app, inner);
    Snapshot { tabs: inner.tabs.clone(), active }
}

/// Persiste qué pestañas están abiertas y cuál es la activa, para
/// restaurarlas al reabrir GitLite (como Opera GX). No reescribe el archivo
/// si el contenido no ha cambiado desde el último guardado.
fn save_session(app: &AppHandle, inner: &mut Inner) {
    let active_index = inner.tabs.iter().position(|t| t.id == inner.active).unwrap_or(0);
    let saved = session::SavedSession {
        urls: inner.tabs.iter().map(|t| t.url.clone()).collect(),
        active_index,
    };
    let Ok(text) = serde_json::to_string(&saved) else { return };
    if text == inner.last_saved {
        return;
    }
    if let Ok(dir) = app_data_dir(app) {
        session::save(&dir, &saved);
        inner.last_saved = text;
    }
}

fn add_tab(app: &AppHandle, inner: &mut Inner, url: &str) {
    let id = inner.next_id;
    inner.next_id += 1;
    inner.tabs.push(Tab {
        id,
        url: url.to_string(),
        title: title_for(url),
        live: false,
        last_used: 0,
    });
    activate(app, inner, id);
}

// NOTA: todos los comandos son `async` a propósito. En Windows, crear webviews
// desde un comando síncrono (hilo principal) puede provocar un deadlock.

#[tauri::command]
async fn snapshot(app: AppHandle, state: State<'_, Browser>) -> Res {
    let mut inner = state.0.lock().map_err(|e| e.to_string())?;
    Ok(snap(&app, &mut inner))
}

#[tauri::command]
async fn new_tab(app: AppHandle, state: State<'_, Browser>, url: Option<String>) -> Res {
    let mut inner = state.0.lock().map_err(|e| e.to_string())?;
    let target = url.map(|u| normalize(&u)).unwrap_or_else(|| NEWTAB_URL.to_string());
    add_tab(&app, &mut inner, &target);
    Ok(snap(&app, &mut inner))
}

#[tauri::command]
async fn switch_tab(app: AppHandle, state: State<'_, Browser>, id: u32) -> Res {
    let mut inner = state.0.lock().map_err(|e| e.to_string())?;
    if inner.tabs.iter().any(|t| t.id == id) {
        activate(&app, &mut inner, id);
    }
    Ok(snap(&app, &mut inner))
}

#[tauri::command]
async fn close_tab(app: AppHandle, state: State<'_, Browser>, id: u32) -> Res {
    let mut inner = state.0.lock().map_err(|e| e.to_string())?;
    let Some(idx) = inner.tabs.iter().position(|t| t.id == id) else {
        return Ok(snap(&app, &mut inner));
    };
    if let Some(wv) = app.get_webview(&label(id)) {
        let _ = wv.close();
    }
    inner.tabs.remove(idx);
    if inner.tabs.is_empty() {
        add_tab(&app, &mut inner, NEWTAB_URL);
    } else if inner.active == id {
        let next = inner.tabs[idx.min(inner.tabs.len() - 1)].id;
        inner.active = 0;
        activate(&app, &mut inner, next);
    }
    Ok(snap(&app, &mut inner))
}

#[tauri::command]
async fn navigate(app: AppHandle, state: State<'_, Browser>, input: String) -> Res {
    let mut inner = state.0.lock().map_err(|e| e.to_string())?;
    let url = normalize(&input);
    let active = inner.active;
    if let Some(wv) = app.get_webview(&label(active)) {
        let js = format!(
            "window.location.href = {};",
            serde_json::to_string(&url).map_err(|e| e.to_string())?
        );
        let _ = wv.eval(&js);
    }
    if let Some(t) = inner.tabs.iter_mut().find(|t| t.id == active) {
        t.title = title_for(&url);
        t.url = url;
    }
    Ok(snap(&app, &mut inner))
}

#[tauri::command]
async fn nav_action(app: AppHandle, state: State<'_, Browser>, action: String) -> Res {
    if action == "home" {
        return navigate(app, state, HOME.to_string()).await;
    }
    let mut inner = state.0.lock().map_err(|e| e.to_string())?;
    if let Some(wv) = app.get_webview(&label(inner.active)) {
        let js = match action.as_str() {
            "back" => "history.back()",
            "forward" => "history.forward()",
            "reload" => "location.reload()",
            _ => "",
        };
        if !js.is_empty() {
            let _ = wv.eval(js);
        }
    }
    Ok(snap(&app, &mut inner))
}

fn app_data_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_credentials(app: AppHandle) -> Result<Vec<CredentialInfo>, String> {
    Ok(vault::list(&app_data_dir(&app)?))
}

#[tauri::command]
async fn add_credential(
    app: AppHandle,
    site: String,
    username: String,
    password: String,
) -> Result<Vec<CredentialInfo>, String> {
    let site = site
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .to_string();
    vault::add(&app_data_dir(&app)?, site, username, password)?;
    Ok(vault::list(&app_data_dir(&app)?))
}

#[tauri::command]
async fn delete_credential(app: AppHandle, id: u32) -> Result<Vec<CredentialInfo>, String> {
    vault::remove(&app_data_dir(&app)?, id)?;
    Ok(vault::list(&app_data_dir(&app)?))
}

/// Abre el selector de archivos nativo, lee el CSV exportado por Chrome u
/// Opera GX (`chrome://settings/passwords` / `opera://settings/passwords` →
/// Exportar contraseñas) y guarda cifradas las credenciales de github.com.
#[tauri::command]
async fn import_passwords(app: AppHandle) -> Result<usize, String> {
    let picked = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || {
            app.dialog()
                .file()
                .add_filter("CSV de contraseñas", &["csv"])
                .set_title("Selecciona el CSV exportado de Chrome u Opera GX")
                .blocking_pick_file()
        }
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(path) = picked else { return Ok(0) };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    vault::import_csv(&app_data_dir(&app)?, &text)
}

/// Rellena el formulario de login de la pestaña activa, para cualquier web
/// (no solo GitHub) si hay una credencial guardada para ese sitio. Usa una
/// heurística genérica: busca el primer campo de contraseña visible y, dentro
/// de su mismo <form> (o si no hay form, en toda la página), el campo de
/// usuario/email más probable. No envía el formulario: lo confirma el usuario.
#[tauri::command]
async fn autofill_active(app: AppHandle, state: State<'_, Browser>) -> Result<bool, String> {
    let active = state.0.lock().map_err(|e| e.to_string())?.active;
    let Some(wv) = app.get_webview(&label(active)) else { return Ok(false) };
    let Ok(url) = wv.url() else { return Ok(false) };
    let host = url.host_str().unwrap_or("").trim_start_matches("www.");
    if host.is_empty() {
        return Ok(false);
    }
    let Some(cred) = vault::find_for_site(&app_data_dir(&app)?, host) else {
        return Ok(false);
    };
    let js = format!(
        r#"(function() {{
            var p = Array.from(document.querySelectorAll('input[type="password"]'))
                .find(el => el.offsetParent !== null);
            if (!p) return false;
            var scope = p.closest('form') || document;
            var isUserish = (el) => {{
                var t = (el.type || '').toLowerCase();
                if (t !== 'text' && t !== 'email' && t !== 'tel') return false;
                var hay = ((el.autocomplete||'') + (el.name||'') + (el.id||'')).toLowerCase();
                return t === 'email' || /user|email|login|correo|usuario/.test(hay) || true;
            }};
            var candidates = Array.from(scope.querySelectorAll('input')).filter(isUserish);
            var u = candidates.find(el => el.offsetParent !== null);
            var setVal = (el, val) => {{
                var proto = Object.getPrototypeOf(el);
                var setter = Object.getOwnPropertyDescriptor(proto, 'value').set;
                setter.call(el, val);
                el.dispatchEvent(new Event('input', {{ bubbles: true }}));
            }};
            if (u) setVal(u, {username});
            setVal(p, {password});
            return true;
        }})()"#,
        username = serde_json::to_string(&cred.username).map_err(|e| e.to_string())?,
        password = serde_json::to_string(&cred.password).map_err(|e| e.to_string())?,
    );
    let _ = wv.eval(&js);
    Ok(true)
}

/// Lo llama `whatsnew.html` una sola vez al cargar: devuelve (y borra) el
/// aviso de "qué hay de nuevo" dejado por una autoactualización reciente.
#[tauri::command]
async fn take_whatsnew(app: AppHandle) -> Result<Option<session::WhatsNew>, String> {
    Ok(session::take_whatsnew(&app_data_dir(&app)?))
}

/// Comprueba en segundo plano si hay una versión nueva, la descarga e instala,
/// y reinicia la app. No bloquea el arranque ni molesta si falla (sin
/// internet, sin releases todavía, etc.): simplemente no hace nada.
async fn check_for_updates(app: AppHandle) {
    let updater = match app.updater() {
        Ok(u) => u,
        Err(e) => {
            eprintln!("updater: no se pudo preparar: {e}");
            return;
        }
    };
    let update = match updater.check().await {
        Ok(Some(u)) => u,
        Ok(None) => return,
        Err(e) => {
            eprintln!("updater: comprobación fallida: {e}");
            return;
        }
    };
    let whatsnew = session::WhatsNew {
        version: update.version.clone(),
        notes: update.body.clone().unwrap_or_default(),
    };
    if let Err(e) = update.download_and_install(|_, _| {}, || {}).await {
        eprintln!("updater: instalación fallida: {e}");
        return;
    }
    if let Ok(dir) = app_data_dir(&app) {
        session::stash_whatsnew(&dir, &whatsnew);
    }
    app.request_restart();
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Browser(Mutex::new(Inner {
            tabs: vec![],
            active: 0,
            next_id: 1,
            tick: 0,
            last_saved: String::new(),
        })))
        .invoke_handler(tauri::generate_handler![
            snapshot, new_tab, switch_tab, close_tab, navigate, nav_action, list_credentials,
            add_credential, delete_credential, import_passwords, autofill_active, take_whatsnew
        ])
        .setup(|app| {
            let win = WindowBuilder::new(app.handle(), "main")
                .title("GitLite")
                .inner_size(1280.0, 800.0)
                .min_inner_size(720.0, 480.0)
                .build()?;

            let ui = WebviewBuilder::new("ui", WebviewUrl::App("index.html".into()));
            #[cfg(windows)]
            let ui = ui.additional_browser_args(WV2_ARGS);
            win.add_child(ui, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1280.0, TOP_H))?;

            let handle = app.handle().clone();
            win.on_window_event(move |e| {
                if let WindowEvent::Resized(_) = e {
                    layout(&handle);
                }
            });

            let state = app.state::<Browser>();
            let mut inner = state.0.lock().unwrap();

            // Restaura las pestañas de la sesión anterior (como Opera GX). Si
            // no hay ninguna guardada, abre una pestaña nueva normal.
            let app_data = app_data_dir(app.handle()).ok();
            let restored = app_data.as_deref().and_then(session::load);
            match restored {
                Some(s) if !s.urls.is_empty() => {
                    let mut ids = Vec::with_capacity(s.urls.len());
                    for url in &s.urls {
                        let id = inner.next_id;
                        inner.next_id += 1;
                        inner.tabs.push(Tab {
                            id,
                            url: url.clone(),
                            title: title_for(url),
                            live: false,
                            last_used: 0,
                        });
                        ids.push(id);
                    }
                    let active_id = ids.get(s.active_index).copied().unwrap_or(ids[0]);
                    activate(app.handle(), &mut inner, active_id);
                }
                _ => add_tab(app.handle(), &mut inner, NEWTAB_URL),
            }

            // Si una autoactualización reciente dejó un aviso de "novedades"
            // pendiente, lo abrimos como pestaña activa por delante de las
            // restauradas.
            if let Some(dir) = &app_data {
                if session::has_pending_whatsnew(dir) {
                    add_tab(app.handle(), &mut inner, WHATSNEW_URL);
                }
            }

            drop(inner);
            layout(app.handle());

            // Comprobación de actualizaciones en segundo plano: no bloquea el
            // arranque y no hace nada si falla (sin red, sin releases, etc.).
            let updater_handle = app.handle().clone();
            tauri::async_runtime::spawn(check_for_updates(updater_handle));

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error al iniciar GitLite");
}
