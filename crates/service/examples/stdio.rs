//! Development helper: answers JSON-line requests on stdio so the interface can run in a browser
//! against the real backend (`pnpm dev:web`). It is never shipped.

use idle_core::GameRegistry;
use idle_service::{Request, Service};
use idle_storage::Storage;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = idle_storage::default_database_path().ok_or("no data directory")?;
    let mut registry = GameRegistry::default();
    registry.register(Arc::new(game_legends_idle::LegendsIdle::default()));
    let service = Service::new(registry, Storage::open(&path)?);
    for line in std::io::stdin().lock().lines() {
        let message: Value = serde_json::from_str(&line?)?;
        let result = if let Some(game) = message["syncKnowledge"].as_str() {
            let info = service
                .sync_knowledge(game, |done, total| {
                    if done % 50 == 0 {
                        eprintln!("{done}/{total}");
                    }
                })
                .await;
            info.map(|i| json!(i))
        } else if let (Some(game), Some(key)) =
            (message["game"].as_str(), message["picture"].as_str())
        {
            let folder = idle_storage::default_pictures_path().ok_or("no data directory")?;
            Ok(json!(service.picture(&folder, game, key).await))
        } else {
            serde_json::from_value::<Request>(message["request"].clone())
                .map_err(|e| e.to_string())
                .and_then(|r| service.handle(r).map_err(|e| e.message()))
        };
        let reply = match result {
            Ok(value) => json!({ "id": message["id"], "ok": value }),
            Err(error) => json!({ "id": message["id"], "error": error }),
        };
        println!("{reply}");
        std::io::stdout().flush()?;
    }
    Ok(())
}
