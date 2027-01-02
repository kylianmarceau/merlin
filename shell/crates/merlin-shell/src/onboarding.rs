//! First run is part of the window, separate from the user's tabs. Chromium
//! decides when a regular profile needs setup and persists completion.
use gpui::{Context, NativeView, Window};
use merlin_macos::{onboarding::Onboarding as Host, services};
use merlin_protocol::{Answer, Call, Request};
use serde_json::{Value, json};

use crate::browser_window::BrowserWindow;

pub(crate) struct Onboarding {
    host: Host,
    pub view: NativeView,
    busy: bool,
}

impl Onboarding {
    pub fn new(window: &mut Window, cx: &mut Context<BrowserWindow>) -> anyhow::Result<Self> {
        let me = cx.weak_entity();
        let (host, view) = Host::new(window, cx, move |raw| {
            let Ok(event) = serde_json::from_str(raw) else { return };
            let me = me.clone();
            // WebKit can call back during AppKit layout. Leave its stack before
            // touching the GPUI window or removing the native view.
            crate::gpui_app::later(move |cx| {
                let _ = me.update(cx, |this, cx| this.onboarding_message(event, cx));
            });
        })?;
        Ok(Self { host, view, busy: false })
    }
}

impl BrowserWindow {
    fn onboarding_message(&mut self, event: Value, cx: &mut Context<Self>) {
        let Some(setup) = &mut self.onboarding else { return };
        if setup.busy {
            return;
        }
        let engine = self.model.read(cx).engine().clone();
        let save = match event["action"].as_str() {
            Some("ready") => {
                let answer = engine.request(&Request::SettingsGet {}, cx);
                cx.spawn(async move |me, cx| {
                    // A fresh Chromium profile loads its search providers asynchronously.
                    let Ok(Answer::Preferences(mut p)) = answer.await else { return };
                    for delay in [120, 300, 750, 1500] {
                        if !p.engines.is_empty() || p.engine_managed {
                            break;
                        }
                        cx.background_executor().timer(std::time::Duration::from_millis(delay)).await;
                        let next = cx.update(|cx| engine.request(&Request::SettingsGet {}, cx));
                        let Ok(Answer::Preferences(settings)) = next.await else { break };
                        p = settings;
                    }
                    let selected = p.engines.iter().find(|e| e.id == p.engine).map(|e| &e.name);
                    let opts = json!({
                        "engines": p.engines.iter().map(|e| &e.name).collect::<Vec<_>>(),
                        "managed": p.engine_managed, "engine": selected
                    });
                    let _ = me.update(cx, |this, _| {
                        if let Some(setup) = &this.onboarding {
                            setup.host.reply(&opts);
                        }
                    });
                })
                .detach();
                return;
            }
            Some("finish") => true,
            Some("skip" | "unavailable") => false,
            _ => return,
        };
        setup.busy = true;
        let model = self.model.clone();
        cx.spawn(async move |me, cx| {
            let choices = &event["settings"];
            let result: Result<(), String> = async {
                let mut brought = None;
                if save {
                    crate::onboarding_choices::apply(&model, choices, cx).await?;
                    brought = crate::onboarding_import::apply(&model, choices, cx).await?;
                }
                engine.call(&Call::SetupFinish {}).map_err(|error| error.0)?;
                cx.update(|cx| {
                    model.update(cx, |model, cx| {
                        model.read_snapshot(cx);
                        // Arc's spaces are still to come, and say so themselves.
                        if save && crate::onboarding_import::brings_spaces(choices) {
                            model.find_arc_spaces(cx);
                        } else if let Some(brought) = brought {
                            model.cheer(brought, None, cx);
                        }
                    })
                });
                if save && choices["useDefault"] == true && !services::is_default_browser() {
                    services::make_default_browser();
                }
                Ok(())
            }
            .await;
            if let Err(message) = result {
                let _ = me.update(cx, |this, _| {
                    if let Some(setup) = &mut this.onboarding {
                        setup.busy = false;
                        setup.host.reply(&json!({"error":message}));
                    }
                });
            }
        })
        .detach();
    }
}
