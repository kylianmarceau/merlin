//! The Rust port against the React shell's own colours and React Native's
//! own curves and springs (`fixtures/theme.json`, written from the React
//! shell's `tokens.ts` by a script kept with it at the `rn-shell-final` tag).

use merlin_protocol::vocabulary::AppearanceAccent as Accent;
use merlin_theme::Rgba;
use merlin_theme::chrome::{
    GlassLook, GlassState, ToolbarColor, control_glass, panel_glass, pinned_tile_ring, pinned_tile_tint, shell_tint_for,
    site_chrome, start_falcon,
};
use merlin_theme::motion::{Curve, Spring};
use merlin_theme::palette::{Mode, Role, palette};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/theme.json")).expect("theme.json parses")
}

fn mode(v: &Value) -> Mode {
    if v == "dark" { Mode::Dark } else { Mode::Light }
}

fn accent(v: &Value) -> Accent {
    Accent::parse(v.as_str().unwrap()).unwrap()
}

#[track_caller]
fn same(actual: Rgba, expected: &Value, what: &str) {
    let expected = Rgba::parse(expected.as_str().unwrap_or_else(|| panic!("{what}: {expected}"))).unwrap();
    assert_eq!((actual.r, actual.g, actual.b), (expected.r, expected.g, expected.b), "{what}: {actual} vs {expected}");
    assert!((actual.a - expected.a).abs() < 1e-4, "{what}: {actual} vs {expected}");
}

fn look(v: &Value) -> GlassLook {
    GlassLook {
        on: v["on"].as_bool().unwrap(),
        translucent: v["translucent"].as_bool().unwrap(),
        tint: v["tint"].as_f64().unwrap(),
        transparency: v["transparency"].as_f64().unwrap(),
        blur: 0.0,
        workspace_color: v.get("workspaceColor").and_then(Value::as_str).and_then(Rgba::parse),
    }
}

#[test]
fn every_role_matches_the_react_palette_in_both_appearances_and_every_colour() {
    let fixture = fixture();
    let mut count = 0;
    for (m, accents) in fixture["palette"].as_object().unwrap() {
        for (a, roles) in accents.as_object().unwrap() {
            let p = palette(mode(&Value::from(m.as_str())), accent(&Value::from(a.as_str())));
            let roles = roles.as_object().unwrap();
            assert_eq!(roles.len(), Role::ALL.len(), "the same roles");
            for (name, value) in roles {
                let role = Role::parse(name).unwrap_or_else(|| panic!("no role {name}"));
                same(p.get(role), value, &format!("{m} {a} {name}"));
                count += 1;
            }
        }
    }
    assert!(count > 2000);
}

#[test]
fn site_colours_match_for_every_style_appearance_and_page() {
    for case in fixture()["siteChrome"].as_array().unwrap() {
        let style = match case["style"].as_str().unwrap() {
            "match" => ToolbarColor::Match,
            "soft" => ToolbarColor::Soft,
            "vivid" => ToolbarColor::Vivid,
            "workspace" => ToolbarColor::Workspace,
            _ => ToolbarColor::White,
        };
        let got = site_chrome(
            mode(&case["mode"]),
            case["site"].as_str(),
            style,
            case["followShell"].as_bool().unwrap(),
            case["surface"].as_str(),
        );
        let want = &case["chrome"];
        let what = format!("{case}");
        same(got.bar, &want["bar"], &what);
        match want["shell"].as_str() {
            Some(_) => same(got.shell.expect("a shell tint"), &want["shell"], &what),
            None => assert_eq!(got.shell, None, "{what}"),
        }
        assert_eq!(got.seamless, want["seamless"].as_bool().unwrap_or(false), "{what}");
        let roles = want["roles"].as_object().unwrap();
        assert_eq!(got.roles.len(), roles.len(), "{what}");
        for (role, colour) in &got.roles {
            same(*colour, &roles[role.name()], &format!("{what} {}", role.name()));
        }
    }
}

#[test]
fn glass_matches_for_every_look() {
    let fixture = fixture();
    for case in fixture["panelGlass"].as_array().unwrap() {
        let got =
            panel_glass(mode(&case["mode"]), accent(&case["accent"]), &look(&case["look"]), case["backing"].as_f64().unwrap());
        let what = format!("{case}");
        same(got.fill, &case["glass"]["fill"], &what);
        same(got.tint, &case["glass"]["tint"], &what);
        assert_eq!(got.fade, case["glass"]["fade"].as_f64().unwrap(), "{what}");
    }
    for case in fixture["controlGlass"].as_array().unwrap() {
        let state = match case["state"].as_str().unwrap() {
            "rest" => GlassState::Rest,
            "lit" => GlassState::Lit,
            "pressed" => GlassState::Pressed,
            _ => GlassState::Active,
        };
        same(
            control_glass(mode(&case["mode"]), accent(&case["accent"]), &look(&case["look"]), state),
            &case["glass"],
            &format!("{case}"),
        );
    }
    for case in fixture["shellTint"].as_array().unwrap() {
        let tint = Rgba::parse(case["tint"].as_str().unwrap()).unwrap();
        same(shell_tint_for(tint, &look(&case["look"])), &case["shell"], &format!("{case}"));
    }
}

#[test]
fn the_falcon_and_pinned_tiles_match() {
    let fixture = fixture();
    for case in fixture["falcon"].as_array().unwrap() {
        let got = start_falcon(mode(&case["mode"]), accent(&case["accent"]), case["space"].as_str());
        let want = &case["falcon"];
        let what = format!("{case}");
        same(got.paint, &want["paint"], &what);
        same(got.shade, &want["shade"], &what);
        same(got.light, &want["light"], &what);
        same(got.fields[0], &want["fields"][0], &what);
        same(got.fields[1], &want["fields"][1], &what);
        same(got.area_light, &want["areaLight"], &what);
    }
    for case in fixture["tiles"].as_array().unwrap() {
        let (site, dark) = (case["site"].as_str(), case["dark"].as_bool().unwrap());
        for (got, want) in [(pinned_tile_tint(site, dark), &case["tint"]), (pinned_tile_ring(site, dark), &case["ring"])] {
            match got {
                Some(colour) => same(colour, want, &format!("{case}")),
                None => assert!(want.is_null(), "{case}"),
            }
        }
    }
}

#[test]
fn bezier_curves_match_react_native() {
    for case in fixture()["curves"].as_array().unwrap() {
        let p: Vec<f64> = case["bezier"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let curve = Curve::Bezier(p[0], p[1], p[2], p[3]);
        for sample in case["samples"].as_array().unwrap() {
            let (x, y) = (sample[0].as_f64().unwrap(), sample[1].as_f64().unwrap());
            assert!((curve.ease(x) - y).abs() < 1e-12, "{p:?} at {x}: {} vs {y}", curve.ease(x));
        }
    }
}

#[test]
fn springs_follow_react_natives_curves() {
    for case in fixture()["springs"].as_array().unwrap() {
        let s = &case["spring"];
        let spring = Spring {
            stiffness: s["stiffness"].as_f64().unwrap(),
            damping: s["damping"].as_f64().unwrap(),
            mass: s["mass"].as_f64().unwrap(),
        };
        let (from, to, velocity) =
            (case["from"].as_f64().unwrap(), case["to"].as_f64().unwrap(), case["velocity"].as_f64().unwrap());
        for point in case["points"].as_array().unwrap() {
            let t = point[0].as_f64().unwrap();
            let (position, speed) = spring.sample(from, to, velocity, t);
            assert!((position - point[1].as_f64().unwrap()).abs() < 1e-9, "{} at {t}", case["name"]);
            assert!((speed - point[2].as_f64().unwrap()).abs() < 1e-6, "{} at {t}", case["name"]);
        }
    }
}
