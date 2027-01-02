//! Translate the first-run form into the same values used by Settings.
//! Site names select a fixed URL, never a URL supplied by the page.

use merlin_protocol::SearchEngine;
use merlin_protocol::vocabulary::AppearanceMode;
use serde_json::Value;

use crate::prefs::NewTabDesign;

#[derive(Debug)]
pub struct Choices<'a> {
    pub tabs: &'static str,
    pub mode: AppearanceMode,
    pub color: &'a str,
    pub design: NewTabDesign,
    pub pins: Vec<&'static str>,
    pub engine: &'a str,
    pub block: bool,
    pub filters: bool,
    pub updates: bool,
    pub modal: bool,
    pub startup: &'static str,
}

impl<'a> Choices<'a> {
    pub fn parse(form: &'a Value) -> Result<Self, &'static str> {
        let flag = |name: &str| form[name].as_bool().ok_or("Check the switches in Privacy and Shortcuts.");
        let tabs = match form["tabs"].as_str() {
            Some("Top") => "top",
            Some("Sidebar") => "side",
            _ => return Err("Choose a tab position."),
        };
        let mode = match form["mode"].as_str() {
            Some("Light") => AppearanceMode::Light,
            Some("Dark") => AppearanceMode::Dark,
            Some("System") => AppearanceMode::System,
            _ => return Err("Choose a theme."),
        };
        let design = match form["design"].as_str() {
            Some("Echo") => NewTabDesign::Echo,
            Some("Keycap") => NewTabDesign::Keycap,
            Some("Merlin 98") => NewTabDesign::Merlin98,
            Some("Signal") => NewTabDesign::Signal,
            _ => return Err("Choose a New Tab design."),
        };
        let mut pins = Vec::new();
        for name in form["pins"].as_array().ok_or("Check your pinned sites.")? {
            let url = match name.as_str() {
                Some("Gmail") => "https://mail.google.com/",
                Some("YouTube") => "https://www.youtube.com/",
                Some("GitHub") => "https://github.com/",
                Some("Notion") => "https://www.notion.so/",
                Some("Figma") => "https://www.figma.com/",
                Some("Spotify") => "https://open.spotify.com/",
                _ => return Err("Choose a site from the list of favorites."),
            };
            if !pins.contains(&url) {
                pins.push(url);
            }
        }
        Ok(Self {
            tabs,
            mode,
            color: form["color"].as_str().ok_or("Choose a Space colour.")?,
            design,
            pins,
            engine: form["engine"].as_str().ok_or("Choose a search engine.")?,
            block: flag("block")?,
            filters: flag("filters")?,
            updates: flag("updates")?,
            modal: flag("modal")?,
            startup: if flag("restore")? { "last" } else { "start" },
        })
    }
}

/// What is said once `brought` has come from `browser`, or `None` when there
/// was nothing to bring.
pub fn imported_text(browser: &str, brought: &[&str]) -> Option<String> {
    let kinds = ["bookmarks", "history", "tabs"];
    let here: Vec<String> = kinds.iter().filter(|kind| brought.contains(kind)).map(|&kind| kind.to_owned()).collect();
    let verb = match &here[..] {
        [] => return None,
        [one] if one == "history" => "is",
        _ => "are",
    };
    Some(format!("Your {} from {browser} {verb} here", crate::spaces::list_names(&here)))
}

/// Chromium assigns IDs per profile and rejects an attempt to set the
/// current provider again. A managed or empty picker keeps its default.
pub fn engine_change<'a>(
    choice: &str,
    engines: &'a [SearchEngine],
    current: &str,
    managed: bool,
) -> Result<Option<&'a str>, &'static str> {
    if managed || choice.is_empty() {
        return Ok(None);
    }
    let engine = engines
        .iter()
        .find(|e| e.id == choice)
        .or_else(|| engines.iter().find(|e| e.name == choice))
        .ok_or("That search engine is unavailable. Choose another in Privacy.")?;
    Ok((engine.id != current).then_some(engine.id.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn form() -> Value {
        json!({
            "tabs":"Sidebar", "mode":"Dark", "color":"Green", "design":"Merlin 98",
            "pins":["GitHub","Figma","GitHub"], "engine":"DuckDuckGo", "block":true,
            "filters":false, "updates":true, "modal":false, "restore":true
        })
    }

    #[test]
    fn an_import_says_what_came() {
        assert_eq!(imported_text("Chrome", &[]), None);
        assert_eq!(imported_text("Chrome", &["spaces"]), None);
        assert_eq!(imported_text("Safari", &["history"]).as_deref(), Some("Your history from Safari is here"));
        assert_eq!(imported_text("Safari", &["bookmarks"]).as_deref(), Some("Your bookmarks from Safari are here"));
        let all = imported_text("Firefox", &["tabs", "history", "bookmarks", "history"]);
        assert_eq!(all.as_deref(), Some("Your bookmarks, history and tabs from Firefox are here"));
    }

    #[test]
    fn choices_preserve_pin_order_and_separate_update_switches() {
        let data = form();
        let c = Choices::parse(&data).unwrap();
        assert_eq!((c.tabs, c.mode, c.design), ("side", AppearanceMode::Dark, NewTabDesign::Merlin98));
        assert_eq!(c.pins, ["https://github.com/", "https://www.figma.com/"]);
        assert!(c.block && c.updates && !c.filters && !c.modal);
        assert_eq!(c.startup, "last");
    }

    #[test]
    fn rejects_invalid_choices_before_writing() {
        for (name, value) in [("design", json!("Other")), ("pins", json!(["file:///tmp/"])), ("modal", json!("true"))] {
            let mut data = form();
            data[name] = value;
            assert!(Choices::parse(&data).is_err());
        }
    }

    #[test]
    fn search_must_be_available_and_changeable() {
        let engines = [SearchEngine { id: "47".into(), name: "DuckDuckGo".into() }];
        assert_eq!(engine_change("DuckDuckGo", &engines, "2", false), Ok(Some("47")));
        assert_eq!(engine_change("47", &engines, "47", false), Ok(None));
        assert_eq!(engine_change("47", &engines, "2", true), Ok(None));
        assert_eq!(engine_change("", &[], "2", false), Ok(None));
        assert!(engine_change("3", &engines, "2", false).is_err());
    }
}
