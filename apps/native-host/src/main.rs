//! Native messaging host: reads length-prefixed JSON from the browser and stores it.
//!
//! It opens no port, runs nothing it receives, and exits when the browser closes the pipe.

mod install;

use game_legends_idle::LegendsIdle;
use idle_core::{DataSource, GameRegistry};
use idle_storage::Storage;
use idle_sync::{MAX_PAYLOAD_BYTES, SyncError};
use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::sync::Arc;

/// `Ok(None)` on a clean end of stream.
fn read_message(input: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut header = [0u8; 4];
    match input.read_exact(&mut header) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        other => other?,
    }
    let length = u32::from_ne_bytes(header) as usize;
    if length > MAX_PAYLOAD_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message too large",
        ));
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body)?;
    Ok(Some(body))
}

fn write_message(output: &mut impl Write, value: &serde_json::Value) -> io::Result<()> {
    let body = value.to_string();
    output.write_all(&(body.len() as u32).to_ne_bytes())?;
    output.write_all(body.as_bytes())?;
    output.flush()
}

fn handle(registry: &GameRegistry, storage: &mut Storage, body: &[u8]) -> serde_json::Value {
    let mut event_id = None;
    let result = idle_sync::parse(body).and_then(|raw| {
        event_id = Some(raw.event_id.clone());
        idle_sync::ingest(registry, storage, &raw, &[DataSource::Live])
    });
    match result {
        Ok(_) => serde_json::json!({ "ok": true, "eventId": event_id }),
        Err(error) => {
            // The message never contains payload values beyond the offending field name.
            let _ = storage.log("warn", "bridge", &error.to_string());
            let text = match error {
                SyncError::Storage(_) => "Não foi possível gravar os dados.",
                SyncError::Game(_) => "O jogo mudou o formato dos dados.",
                _ => "Dados recusados pelo app.",
            };
            serde_json::json!({ "ok": false, "eventId": event_id, "error": text })
        }
    }
}

fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let path = idle_storage::default_database_path().ok_or("no data directory")?;
    let mut storage = Storage::open(&path)?;
    let mut registry = GameRegistry::default();
    registry.register(Arc::new(LegendsIdle::default()));
    let (mut input, mut output) = (io::stdin().lock(), io::stdout().lock());
    while let Some(body) = read_message(&mut input)? {
        write_message(&mut output, &handle(&registry, &mut storage, &body))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let argument = std::env::args().nth(1).unwrap_or_default();
    let result: Result<(), Box<dyn std::error::Error>> = match argument.as_str() {
        "--install" => install::install().map_err(Into::into).and_then(|files| {
            if files.is_empty() {
                return Err("no supported browser found".into());
            }
            files.iter().for_each(|f| println!("{}", f.display()));
            Ok(())
        }),
        "--status" => install::status().map_err(Into::into).map(|browsers| {
            let names = |only: bool| -> Vec<&String> {
                let found = browsers.iter().filter(|(_, ours)| *ours || !only);
                found.map(|(name, _)| name).collect()
            };
            println!(
                "{}",
                serde_json::json!({ "browsers": names(false), "installed": names(true) })
            );
        }),
        "--uninstall" => install::uninstall().map_err(Into::into),
        origin if install::is_allowed_origin(origin) => serve(),
        _ => Err("this program is started by the browser".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("idle-companion-host: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn setup() -> (GameRegistry, Storage) {
        let mut registry = GameRegistry::default();
        registry.register(Arc::new(LegendsIdle::default()));
        (registry, Storage::in_memory().unwrap())
    }

    fn message(event: &str, source: &str, game: &str) -> Vec<u8> {
        json!({
            "gameId": game, "schemaVersion": 1, "accountKey": "abc", "eventId": event,
            "capturedAt": idle_core::now_ms(), "source": source,
            "sections": { "champions": { "champions": [{ "id": "yone", "level": 2, "power": 1, "worn": [] }] } }
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn framing_round_trips_and_rejects_oversized_messages() {
        let mut wire = vec![];
        write_message(&mut wire, &json!({ "a": 1 })).unwrap();
        let mut cursor = io::Cursor::new(wire);
        assert_eq!(read_message(&mut cursor).unwrap().unwrap(), br#"{"a":1}"#);
        assert!(read_message(&mut cursor).unwrap().is_none());
        assert!(read_message(&mut io::Cursor::new(u32::MAX.to_ne_bytes())).is_err());
    }

    #[test]
    fn stores_live_data_and_refuses_everything_else() {
        let (registry, mut storage) = setup();
        assert_eq!(
            handle(
                &registry,
                &mut storage,
                &message("1", "live", "legends-idle")
            )["ok"],
            true
        );
        assert_eq!(
            handle(
                &registry,
                &mut storage,
                &message("1", "live", "legends-idle")
            )["ok"],
            true
        );
        assert_eq!(storage.profiles().unwrap().len(), 1);
        for bad in [
            message("2", "demo", "legends-idle"),
            message("3", "live", "other-game"),
            b"{".to_vec(),
            b"[]".to_vec(),
        ] {
            assert_eq!(handle(&registry, &mut storage, &bad)["ok"], false);
        }
        assert_eq!(
            storage
                .events(&storage.profiles().unwrap()[0].id, 10)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn only_our_extension_may_start_the_host() {
        assert!(install::is_allowed_origin(&format!(
            "chrome-extension://{}/",
            install::EXTENSION_ID
        )));
        assert!(!install::is_allowed_origin(
            "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/"
        ));
        assert!(!install::is_allowed_origin(""));
    }
}
