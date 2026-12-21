// Session YouTube : YouTube demande parfois de se connecter (« not a bot »).
// Deux sources : la connexion faite dans l'app (page Google officielle, cookies
// gardés par WebView2) ou un navigateur déjà connecté.
use crate::data_dir;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::webview::Cookie;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

const LOGIN_URL: &str = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26app%3Ddesktop%26next%3D%252F";

/// Arguments yt-dlp de la session. Le fichier de cookies temporaire éventuel
/// est effacé dès que cette valeur est détruite.
#[derive(Default)]
pub struct Session {
    pub args: Vec<String>,
    file: Option<PathBuf>,
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(f) = &self.file {
            let _ = std::fs::remove_file(f);
        }
    }
}

fn session_dir() -> PathBuf {
    data_dir().join("session")
}

/// Efface les fichiers laissés par un arrêt brutal.
pub fn clean_leftovers() {
    let _ = std::fs::remove_dir_all(session_dir());
}

/// Ne pas appeler depuis le fil principal (blocage de WebView2 sous Windows).
fn youtube_cookies(app: &AppHandle) -> Vec<Cookie<'static>> {
    app.get_webview_window("main")
        .and_then(|w| w.cookies_for_url("https://www.youtube.com/".parse().unwrap()).ok())
        .unwrap_or_default()
}

fn is_logged_in(cookies: &[Cookie<'static>]) -> bool {
    cookies.iter().any(|c| c.name() == "LOGIN_INFO")
}

/// Format Netscape, celui que lit `yt-dlp --cookies`.
fn netscape(cookies: &[Cookie<'static>]) -> String {
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    for c in cookies {
        let domain = c.domain().unwrap_or("youtube.com").trim_start_matches('.');
        if !(domain == "youtube.com" || domain.ends_with(".youtube.com"))
            || [c.name(), c.value()].iter().any(|v| v.contains(['\t', '\r', '\n']))
        {
            continue;
        }
        let secure = if c.secure().unwrap_or(false) { "TRUE" } else { "FALSE" };
        let expires = c.expires_datetime().map(|t| t.unix_timestamp()).unwrap_or(0);
        out.push_str(&format!(
            ".{domain}\tTRUE\t{}\t{secure}\t{expires}\t{}\t{}\n",
            c.path().unwrap_or("/"),
            c.name(),
            c.value()
        ));
    }
    out
}

pub fn resolve(app: &AppHandle, source: &str) -> Result<Session, String> {
    match source {
        "" => Ok(Session::default()),
        "app" => {
            let cookies = youtube_cookies(app);
            if !is_logged_in(&cookies) {
                return Err("SESSION_REQUISE".into());
            }
            static N: AtomicU64 = AtomicU64::new(0);
            let dir = session_dir();
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let file = dir.join(format!("{}-{}.txt", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
            let session = Session {
                args: vec!["--cookies".into(), file.to_string_lossy().into_owned()],
                file: Some(file.clone()),
            };
            std::fs::write(&file, netscape(&cookies)).map_err(|e| e.to_string())?;
            Ok(session)
        }
        browser => {
            // Navigateurs dérivés de Firefox : yt-dlp les lit si on donne le profil.
            let spec = match firefox_like(browser) {
                Some(profile) => format!("firefox:{}", profile.display()),
                None => browser.to_string(),
            };
            Ok(Session { args: vec!["--cookies-from-browser".into(), spec], file: None })
        }
    }
}

// --------------------------------------------------------------------------- navigateurs

/// Profil utilisé le plus récemment d'un navigateur de la famille Firefox.
fn firefox_like(id: &str) -> Option<PathBuf> {
    let folder = match id {
        "firefox" => "Mozilla\\Firefox",
        "zen" => "zen",
        "librewolf" => "librewolf",
        "floorp" => "Floorp",
        "waterfox" => "Waterfox",
        _ => return None,
    };
    let profiles = dirs::config_dir()?.join(folder).join("Profiles");
    std::fs::read_dir(profiles)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let m = std::fs::metadata(e.path().join("cookies.sqlite")).ok()?;
            Some((m.modified().ok()?, e.path()))
        })
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

/// Navigateurs présents sur ce PC, les plus fiables d'abord.
pub fn installed_browsers() -> Vec<String> {
    let mut v: Vec<String> = ["firefox", "zen", "librewolf", "floorp", "waterfox"]
        .iter()
        .filter(|b| firefox_like(b).is_some())
        .map(|b| b.to_string())
        .collect();
    let local = dirs::data_local_dir().unwrap_or_default();
    let roaming = dirs::config_dir().unwrap_or_default();
    for (id, path) in [
        ("chrome", local.join("Google\\Chrome\\User Data")),
        ("edge", local.join("Microsoft\\Edge\\User Data")),
        ("brave", local.join("BraveSoftware\\Brave-Browser\\User Data")),
        ("vivaldi", local.join("Vivaldi\\User Data")),
        ("opera", roaming.join("Opera Software\\Opera Stable")),
    ] {
        if path.is_dir() {
            v.push(id.into());
        }
    }
    v
}

// --------------------------------------------------------------------------- connexion

#[tauri::command]
pub async fn youtube_status(app: AppHandle) -> bool {
    tauri::async_runtime::spawn_blocking(move || is_logged_in(&youtube_cookies(&app)))
        .await
        .unwrap_or(false)
}

fn forget(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    for c in w.cookies().unwrap_or_default() {
        let d = c.domain().unwrap_or("").trim_start_matches('.').to_string();
        if d.ends_with("youtube.com") || d.contains("google.") {
            // `Cookie::domain()` retire un point initial, et WebView2 distingue
            // « .youtube.com » de « youtube.com » : on efface les deux formes.
            let mut dotted = c.clone();
            dotted.set_domain(format!("..{d}"));
            let _ = w.delete_cookie(dotted);
            let _ = w.delete_cookie(c);
        }
    }
}

#[tauri::command]
pub async fn youtube_logout(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        forget(&app);
        if is_logged_in(&youtube_cookies(&app)) {
            return Err("La déconnexion a échoué.".to_string());
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ouvre la page de connexion Google et attend la connexion ou la fermeture.
/// L'app ne voit jamais le mot de passe ; cette fenêtre n'a accès à aucune commande.
#[tauri::command]
pub async fn youtube_login(app: AppHandle) -> Result<bool, String> {
    if let Some(w) = app.get_webview_window("login") {
        let _ = w.set_focus();
        return Err("La fenêtre de connexion est déjà ouverte.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        forget(&app);
        WebviewWindowBuilder::new(&app, "login", WebviewUrl::External(LOGIN_URL.parse().unwrap()))
            .title("Connexion à YouTube")
            .inner_size(540.0, 760.0)
            .center()
            .on_navigation(|u| matches!(u.scheme(), "https" | "about" | "blob" | "data"))
            .on_page_load(|w, p| {
                // Affiche le site réel dans le titre, faute de barre d'adresse.
                let _ = w.set_title(&format!("Connexion à YouTube — {}", p.url().host_str().unwrap_or("")));
            })
            .build()
            .map_err(|e| e.to_string())?;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let ok = is_logged_in(&youtube_cookies(&app));
            let window = app.get_webview_window("login");
            if ok {
                if let Some(w) = window {
                    std::thread::sleep(Duration::from_secs(2));
                    let _ = w.close();
                }
                return Ok(true);
            }
            if window.is_none() {
                return Ok(false);
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netscape_keeps_only_youtube_and_is_well_formed() {
        let c = |s: &str| Cookie::parse(s.to_string()).unwrap();
        let out = netscape(&[
            c("LOGIN_INFO=abc; Domain=.youtube.com; Path=/; Secure; HttpOnly"),
            c("NID=x; Domain=.google.com; Path=/"),
            c("E=1; Domain=.evilyoutube.com; Path=/"),
        ]);
        assert_eq!(
            out,
            "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t0\tLOGIN_INFO\tabc\n"
        );
    }
}
