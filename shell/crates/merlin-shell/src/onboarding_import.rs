//! Import selected profile data through the first-run window's native-only API.
use merlin_theme::motion::duration;
use std::time::Instant;

use gpui::{AsyncApp, Entity};
use merlin_protocol::{Transport, validate::decode_reply, vocabulary::method};
use merlin_state::onboarding::imported_text;
use serde_json::{Value, json};

use crate::engine::{AbiTransport, Engine};
use crate::model::WindowModel;

/// What the pages come from: setup's import, or another browser's spaces,
/// which can come at any time (`arc_spaces.rs`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Setup,
    Spaces,
}

pub(crate) fn batch(engine: &Engine, from: Source, category: &str, entries: &[Value]) -> Result<usize, String> {
    let args = json!({"category": category, "entries": entries, "spaces": from == Source::Spaces}).to_string();
    let raw = AbiTransport.call(engine.window_id(), method::SETUP_IMPORT_BATCH, &args).map_err(|e| e.0)?;
    let count = decode_reply(&raw).map_err(|e| e.0)?;
    count
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .filter(|&n| n <= entries.len())
        .ok_or_else(|| "Merlin couldn’t confirm the import.".into())
}

/// Whether Arc's spaces come with the import: they are chosen one by one
/// once the window shows (`arc_spaces.rs`).
pub fn brings_spaces(choices: &Value) -> bool {
    choices["browser"] == "Arc" && choices["openTabs"] == true
}

/// Brings what was chosen. Says what came, once it is all here.
pub async fn apply(model: &Entity<WindowModel>, choices: &Value, cx: &mut AsyncApp) -> Result<Option<String>, String> {
    let browser = choices["browser"].as_str().ok_or("Choose a browser in Import.")?;
    if browser == "Start fresh" {
        return Ok(None);
    }
    let categories: Vec<_> = [("bookmarks", "bookmarks"), ("history", "history"), ("openTabs", "tabs")]
        .into_iter()
        .filter_map(|(key, name)| (choices[key] == true).then_some(name))
        .map(|name| if name == "tabs" && brings_spaces(choices) { "spaces" } else { name })
        .collect();
    if categories.is_empty() {
        return Ok(None);
    }
    let profile = choices["profile"].as_str().filter(|s| !s.is_empty()).ok_or("Choose a profile in Import.")?.to_owned();
    let from = browser;
    let browser = browser.to_ascii_lowercase();
    let selected = categories.join(",");
    let batches = cx
        .background_executor()
        .spawn(async move { merlin_macos::onboarding_import::read(&browser, &profile, &selected) })
        .await?;
    let engine = cx.update(|cx| model.read(cx).engine().clone());
    let mut start = Instant::now();
    let mut brought = Vec::new();
    for data in batches {
        if !categories.contains(&data.category.as_str()) {
            return Err("Check the selected categories in Import.".into());
        }
        if batch(&engine, Source::Setup, &data.category, &data.entries)? > 0 {
            brought.push(data.category);
        }
        // Let AppKit paint and handle input during a large profile import.
        if start.elapsed() >= duration::IMPORT_SLICE {
            cx.background_executor().timer(duration::IMPORT_YIELD).await;
            start = Instant::now();
        }
    }
    let brought: Vec<&str> = brought.iter().map(AsRef::as_ref).collect();
    Ok(imported_text(from, &brought))
}
