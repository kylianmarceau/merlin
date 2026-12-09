//! A workspace's colour over the window (`state/workspaceTheme.ts`).

use serde::{Deserialize, Serialize};

/// The textures a workspace colour can take.
pub const TEXTURES: [&str; 4] = ["grain", "sand", "denim", "tweed"];

/// `WorkspaceTheme`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceTheme {
    /// One to three "#rrggbb" colours.
    pub stops: Vec<String>,
    pub intensity: f64,
    pub translucency: f64,
    pub angle: f64,
    pub noise: f64,
    pub texture: String,
}

impl WorkspaceTheme {
    /// A new theme of one colour.
    pub fn new(color: impl Into<String>) -> Self {
        Self { stops: vec![color.into()], intensity: 0.55, translucency: 0.7, angle: 135.0, noise: 0.0, texture: "grain".into() }
    }
}

fn is_hex(stop: &str) -> bool {
    stop.len() == 7 && stop.starts_with('#') && stop[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// A theme read back, or `None` for anything malformed.
pub fn parse_workspace_theme(value: &serde_json::Value) -> Option<WorkspaceTheme> {
    let theme: WorkspaceTheme = serde_json::from_value(value.clone()).ok()?;
    let amount = |n: f64| (0.0..=1.0).contains(&n);
    let ok = (1..=3).contains(&theme.stops.len())
        && theme.stops.iter().all(|s| is_hex(s))
        && amount(theme.intensity)
        && amount(theme.translucency)
        && amount(theme.noise)
        && theme.angle.is_finite()
        && (0.0..=360.0).contains(&theme.angle)
        && TEXTURES.contains(&theme.texture.as_str());
    ok.then_some(theme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_well_formed_themes_are_read() {
        let good = json!({ "stops": ["#112233", "#AABBCC"], "intensity": 0.5, "translucency": 1, "angle": 90, "noise": 0, "texture": "sand" });
        assert_eq!(parse_workspace_theme(&good).unwrap().stops.len(), 2);
        for bad in [
            json!({ "stops": [], "intensity": 0.5, "translucency": 1, "angle": 90, "noise": 0, "texture": "sand" }),
            json!({ "stops": ["red"], "intensity": 0.5, "translucency": 1, "angle": 90, "noise": 0, "texture": "sand" }),
            json!({ "stops": ["#112233"], "intensity": 2, "translucency": 1, "angle": 90, "noise": 0, "texture": "sand" }),
            json!({ "stops": ["#112233"], "intensity": 0.5, "translucency": 1, "angle": 400, "noise": 0, "texture": "sand" }),
            json!({ "stops": ["#112233"], "intensity": 0.5, "translucency": 1, "angle": 90, "noise": 0, "texture": "silk" }),
            json!(null),
        ] {
            assert!(parse_workspace_theme(&bad).is_none(), "{bad}");
        }
    }
}
