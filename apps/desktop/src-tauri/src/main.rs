#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod companion;

use bridge::BridgeStatus;
use game_legends_idle::LegendsIdle;
use idle_core::GameRegistry;
use idle_service::{Request, Service};
use idle_storage::Storage;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

type App<'a> = State<'a, Arc<Service>>;

const WATCH_INTERVAL: Duration = Duration::from_secs(2);
/// Advice for the menu bar and notifications needs no more than this.
const ADVICE_INTERVAL: Duration = Duration::from_secs(10);
const IDLE_INTERVAL: Duration = Duration::from_secs(120);

#[tauri::command(async)]
fn request(service: App, request: Request) -> Result<Value, String> {
    service.handle(request).map_err(|e| {
        service.log("error", "app", &e.to_string());
        e.message()
    })
}

#[tauri::command]
async fn sync_knowledge(
    app: AppHandle,
    service: App<'_>,
    game_id: String,
) -> Result<Value, String> {
    let progress = move |done: u32, total: u32| {
        let _ = app.emit(
            "knowledge-progress",
            json!({ "done": done, "total": total }),
        );
    };
    let info = service.sync_knowledge(&game_id, progress).await?;
    Ok(json!(info))
}

#[tauri::command(async)]
fn bridge_status() -> Result<BridgeStatus, String> {
    bridge::status()
}

#[tauri::command(async)]
fn bridge_install() -> Result<BridgeStatus, String> {
    bridge::install()
}

#[tauri::command(async)]
fn bridge_uninstall() -> Result<BridgeStatus, String> {
    bridge::uninstall()
}

#[tauri::command(async)]
fn reveal_extension(app: AppHandle) -> Result<String, String> {
    let folder = bridge::export_extension(&app)?;
    app.opener()
        .reveal_item_in_dir(folder.join("manifest.json"))
        .map_err(|e| e.to_string())?;
    Ok(folder.display().to_string())
}

/// Saves an export in the downloads folder and shows it.
#[tauri::command(async)]
fn save_export(app: AppHandle, service: App, profile_id: String) -> Result<String, String> {
    let text = service
        .handle(Request::Export { profile_id })
        .map_err(|e| e.message())?;
    let file = app
        .path()
        .download_dir()
        .map_err(|e| e.to_string())?
        .join(format!("idle-companion-{}.json", idle_core::now_ms()));
    std::fs::write(&file, text.as_str().unwrap_or_default())
        .map_err(|_| "Não foi possível gravar na pasta Downloads.".to_owned())?;
    let _ = app.opener().reveal_item_in_dir(&file);
    Ok(file.display().to_string())
}

/// Opens a page in the player's browser. Only sites declared by registered games are accepted.
#[tauri::command(async)]
fn open_site(app: AppHandle, service: App, url: String) -> Result<(), String> {
    let games = service.handle(Request::Games).map_err(|e| e.message())?;
    let allowed = games.as_array().into_iter().flatten().any(|game| {
        ["website", "knowledgeUrl"].iter().any(|key| {
            let site = game["descriptor"][key].as_str().unwrap_or_default();
            let mut parts = site.splitn(4, '/');
            let origin = match (parts.next(), parts.next(), parts.next()) {
                (Some("https:"), Some(""), Some(host)) => format!("https://{host}/"),
                _ => return false,
            };
            url.starts_with(&origin) || format!("{url}/") == origin
        })
    });
    if !allowed {
        return Err("Endereço não permitido.".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// Tells the window when the bridge stored something. One pragma read, no polling of the game.
fn watch(app: AppHandle, service: Arc<Service>) {
    std::thread::spawn(move || {
        let mut last = service.data_version().ok();
        let mut herald = companion::Herald::default();
        companion::update(&app, &service, &mut herald);
        let mut checked = Instant::now();
        let mut pending = false;
        loop {
            std::thread::sleep(WATCH_INTERVAL);
            let version = service.data_version().ok();
            if version != last {
                last = version;
                let _ = app.emit("data-changed", ());
                pending = true;
            }
            // The clock matters too: an old reading means the game was closed.
            let since = checked.elapsed();
            if pending && since >= ADVICE_INTERVAL || since >= IDLE_INTERVAL {
                companion::update(&app, &service, &mut herald);
                (pending, checked) = (false, Instant::now());
            }
        }
    });
}

async fn picture(service: &Service, path: &str) -> Option<Vec<u8>> {
    let (game, key) = path.trim_start_matches('/').split_once('/')?;
    let folder = idle_storage::default_pictures_path()?;
    std::fs::read(service.picture(&folder, game, key).await?).ok()
}

fn main() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            companion::show_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        // `picture://localhost/<game>/<kind>/<name>`: read-only, PNG only, resolved by the service.
        .register_asynchronous_uri_scheme_protocol("picture", |context, request, responder| {
            let service = context.app_handle().state::<Arc<Service>>().inner().clone();
            tauri::async_runtime::spawn(async move {
                let bytes = picture(&service, request.uri().path()).await;
                let response = tauri::http::Response::builder()
                    .status(if bytes.is_some() { 200 } else { 404 })
                    .header("content-type", "image/png")
                    .header("cache-control", "max-age=86400");
                if let Ok(response) = response.body(bytes.unwrap_or_default()) {
                    responder.respond(response);
                }
            });
        })
        // The window starts hidden: showing it only once drawn avoids a blank flash.
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Finished {
                let _ = webview.window().show();
            }
        })
        // Closing the window keeps the companion in the menu bar; "Sair" really quits.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            let path = idle_storage::default_database_path().ok_or("no data directory")?;
            let mut registry = GameRegistry::default();
            registry.register(Arc::new(LegendsIdle::default()));
            let service = Arc::new(Service::new(registry, Storage::open(&path)?));
            service.prune()?;
            app.manage(service.clone());
            companion::install(app.handle())?;
            watch(app.handle().clone(), service);
            bridge::refresh_extension(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            request,
            sync_knowledge,
            bridge_status,
            bridge_install,
            bridge_uninstall,
            reveal_extension,
            save_export,
            open_site
        ])
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                companion::show_window(_app);
            }
        }),
        Err(error) => {
            eprintln!("idle-companion: {error}");
            std::process::exit(1);
        }
    }
}
