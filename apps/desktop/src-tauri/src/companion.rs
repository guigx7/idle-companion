//! The companion outside the window: menu bar icon and system notifications.

use idle_core::{Millis, Priority, Recommendation, now_ms};
use idle_service::Service;
use std::collections::{BTreeSet, HashMap};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_notification::NotificationExt;

const TRAY: &str = "companion";
const SHOWN: usize = 4;
/// The same advice may flicker while the player acts on it.
const REPEAT_MS: Millis = 30 * 60_000;

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn menu(app: &AppHandle, lines: &[String]) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    for (i, line) in lines.iter().enumerate() {
        menu.append(&MenuItem::with_id(
            app,
            format!("advice{i}"),
            line,
            true,
            None::<&str>,
        )?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        "open",
        "Abrir Idle Companion",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(app, "quit", "Sair", true, None::<&str>)?)?;
    Ok(menu)
}

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY)
        .icon(tauri::include_image!("icons/tray.png"))
        .icon_as_template(true)
        .tooltip("Idle Companion")
        .menu(&menu(app, &["Procurando o jogo…".into()])?)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "quit" => app.exit(0),
            _ => show_window(app),
        })
        .build(app)?;
    Ok(())
}

/// Decides what deserves an interruption: important, new, and not said a moment ago.
#[derive(Default)]
pub struct Herald {
    present: Option<BTreeSet<String>>,
    announced: HashMap<String, Millis>,
}

impl Herald {
    fn news<'a>(&mut self, advice: &'a [Recommendation], now: Millis) -> Vec<&'a Recommendation> {
        let important = advice.iter().filter(|r| r.priority >= Priority::High);
        let important: Vec<&Recommendation> = important.collect();
        let ids = important.iter().map(|r| r.id.clone()).collect();
        // What was already there when the app opened is on the screen, not news.
        let Some(before) = self.present.replace(ids) else {
            return vec![];
        };
        self.announced.retain(|_, at| now - *at < REPEAT_MS);
        let fresh: Vec<_> = important
            .into_iter()
            .filter(|r| !before.contains(&r.id) && !self.announced.contains_key(&r.id))
            .collect();
        for rec in &fresh {
            self.announced.insert(rec.id.clone(), now);
        }
        fresh
    }
}

/// Called when the bridge stored something new.
pub fn update(app: &AppHandle, service: &Service, herald: &mut Herald) {
    let advice = match service.current_advice() {
        Ok(advice) => advice,
        Err(error) => return service.log("warn", "companion", &error.to_string()),
    };
    let lines: Vec<String> = match &advice {
        None => vec!["O jogo está fechado".into()],
        Some(list) if list.is_empty() => vec!["Tudo em ordem".into()],
        Some(list) => list.iter().take(SHOWN).map(|r| r.title.clone()).collect(),
    };
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY), menu(app, &lines)) {
        let _ = tray.set_menu(Some(menu));
    }
    let Some(advice) = advice else {
        herald.present = None; // the next time the game opens starts quiet again
        return;
    };
    let news = herald.news(&advice, now_ms());
    let watching = app
        .get_webview_window("main")
        .is_some_and(|w| w.is_focused().unwrap_or(false));
    if watching || !service.notifies() {
        return;
    }
    if let Some(first) = news.first() {
        let body = match news.len() {
            1 => first.reason.clone(),
            n => format!("E mais {}. Abra o app para ver.", n - 1),
        };
        let sent = app
            .notification()
            .builder()
            .title(&first.title)
            .body(body)
            .show();
        if let Err(error) = sent {
            service.log("warn", "companion", &error.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn advice(id: &str, priority: &str) -> Recommendation {
        serde_json::from_value(json!({
            "id": id, "gameId": "g", "profileId": "p", "championIds": [], "category": "hunt",
            "priority": priority, "title": id, "reason": "", "steps": [], "objective": "",
            "costs": [], "effects": [], "risks": [], "blockers": [], "confidence": "high",
            "sources": [], "snapshotId": "", "ruleVersion": "", "dataObservedAt": 0, "generatedAt": 0
        }))
        .unwrap()
    }

    #[test]
    fn only_new_and_important_advice_interrupts_and_never_twice_in_a_row() {
        let mut herald = Herald::default();
        let mut said = |list: &[Recommendation], now| {
            let news = herald.news(list, now);
            news.iter().map(|r| r.id.clone()).collect::<Vec<_>>()
        };
        let (idle, sell) = (advice("idle", "critical"), advice("sell", "low"));
        assert!(
            said(&[advice("old", "high")], 0).is_empty(),
            "opening the app is quiet"
        );
        assert_eq!(said(&[idle.clone(), sell], 1), ["idle"]);
        assert!(said(&[], 2).is_empty());
        assert!(said(std::slice::from_ref(&idle), 3).is_empty(), "flicker");
        assert!(said(&[], 4).is_empty());
        assert_eq!(said(&[idle], REPEAT_MS + 5), ["idle"]);
    }
}
