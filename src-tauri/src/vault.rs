//! Almacén local de contraseñas.
//!
//! En Windows se cifra con **DPAPI** (`CryptProtectData`), la misma API que usan
//! Chrome/Edge/Opera para proteger las contraseñas guardadas: la clave está
//! ligada a la cuenta de Windows del usuario, así que el archivo cifrado no
//! sirve de nada copiado a otra máquina o leído por otro usuario del mismo PC.
//!
//! El build de Linux (usado solo para `cargo check`/desarrollo en este
//! contenedor; GitLite se distribuye únicamente para Windows) usa un cifrado
//! reversible trivial para que el código compile. **No se usa en producción.**

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
pub struct Credential {
    pub id: u32,
    pub site: String,
    pub username: String,
    #[serde(skip_serializing)]
    pub password: String,
}

/// Versión sin contraseña, para mandar a la UI.
#[derive(Clone, Serialize)]
pub struct CredentialInfo {
    pub id: u32,
    pub site: String,
    pub username: String,
}

impl From<&Credential> for CredentialInfo {
    fn from(c: &Credential) -> Self {
        Self { id: c.id, site: c.site.clone(), username: c.username.clone() }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Store {
    next_id: u32,
    items: Vec<Credential>,
}

fn store_path(app_data: &std::path::Path) -> PathBuf {
    app_data.join("vault.dat")
}

#[cfg(windows)]
mod crypto {
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    };

    fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut u8 }
    }

    /// Cifra con la clave maestra de la cuenta de Windows actual (DPAPI).
    pub fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
        let input = blob(plain);
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptProtectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
            .map_err(|e| e.to_string())?;
            let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(windows::Win32::Foundation::HLOCAL(out.pbData as *mut _)));
            Ok(result)
        }
    }

    pub fn unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
        let input = blob(cipher);
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
            .map_err(|e| e.to_string())?;
            let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(windows::Win32::Foundation::HLOCAL(out.pbData as *mut _)));
            Ok(result)
        }
    }
}

#[cfg(not(windows))]
mod crypto {
    // Solo para compilar/depurar fuera de Windows. GitLite no se distribuye
    // para otros sistemas, así que esta ruta nunca protege datos reales.
    const PAD: u8 = 0x5A;

    pub fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
        Ok(plain.iter().map(|b| b ^ PAD).collect())
    }

    pub fn unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
        Ok(cipher.iter().map(|b| b ^ PAD).collect())
    }
}

fn load(app_data: &std::path::Path) -> Store {
    let path = store_path(app_data);
    let Ok(cipher) = fs::read(&path) else { return Store::default() };
    let Ok(plain) = crypto::unprotect(&cipher) else { return Store::default() };
    serde_json::from_slice(&plain).unwrap_or_default()
}

fn save(app_data: &std::path::Path, store: &Store) -> Result<(), String> {
    fs::create_dir_all(app_data).map_err(|e| e.to_string())?;
    let plain = serde_json::to_vec(store).map_err(|e| e.to_string())?;
    let cipher = crypto::protect(&plain)?;
    fs::write(store_path(app_data), cipher).map_err(|e| e.to_string())
}

pub fn list(app_data: &std::path::Path) -> Vec<CredentialInfo> {
    load(app_data).items.iter().map(CredentialInfo::from).collect()
}

pub fn find_for_site(app_data: &std::path::Path, site: &str) -> Option<Credential> {
    load(app_data).items.into_iter().find(|c| site.contains(&c.site) || c.site.contains(site))
}

pub fn add(app_data: &std::path::Path, site: String, username: String, password: String) -> Result<CredentialInfo, String> {
    let mut store = load(app_data);
    let id = store.next_id;
    store.next_id += 1;
    let cred = Credential { id, site, username, password };
    let info = CredentialInfo::from(&cred);
    store.items.push(cred);
    save(app_data, &store)?;
    Ok(info)
}

pub fn remove(app_data: &std::path::Path, id: u32) -> Result<(), String> {
    let mut store = load(app_data);
    store.items.retain(|c| c.id != id);
    save(app_data, &store)
}

/// Importa un CSV exportado por Chrome u Opera GX (columnas `name,url,username,password`).
/// Se importan las credenciales de cualquier web, no solo github.com: GitLite
/// las usa para autorrellenar el login de cualquier página que visites, igual
/// que haría el propio Chrome.
pub fn import_csv(app_data: &std::path::Path, csv_text: &str) -> Result<usize, String> {
    let mut store = load(app_data);
    let mut rdr = csv::ReaderBuilder::new().has_headers(true).from_reader(csv_text.as_bytes());
    let headers = rdr.headers().map_err(|e| e.to_string())?.clone();
    let idx = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));
    let (Some(i_url), Some(i_user), Some(i_pass)) = (idx("url"), idx("username"), idx("password"))
    else {
        return Err("El CSV no tiene las columnas esperadas (url, username, password)".into());
    };

    let mut imported = 0;
    for rec in rdr.records().flatten() {
        let url = rec.get(i_url).unwrap_or_default();
        let username = rec.get(i_user).unwrap_or_default();
        let password = rec.get(i_pass).unwrap_or_default();
        if username.is_empty() || password.is_empty() {
            continue;
        }
        let host = url
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or("")
            .trim_start_matches("www.");
        if host.is_empty() {
            continue;
        }
        // Evita duplicados si ya existe el mismo usuario para el mismo sitio.
        if store.items.iter().any(|c| c.site == host && c.username == username) {
            continue;
        }
        let id = store.next_id;
        store.next_id += 1;
        store.items.push(Credential {
            id,
            site: host.to_string(),
            username: username.to_string(),
            password: password.to_string(),
        });
        imported += 1;
    }
    save(app_data, &store)?;
    Ok(imported)
}
