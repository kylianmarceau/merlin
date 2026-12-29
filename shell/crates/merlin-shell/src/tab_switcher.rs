//! Draw the current Control-Tab selection without giving the cards keyboard
//! focus. Preview work belongs to this one open switcher in this window.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{AnyElement, App, Context, Entity, RenderImage, WeakEntity, Window};
use merlin_protocol::{Answer, Call, TabEngine};
use merlin_theme::motion::{curve, duration};
use merlin_ui::highlight::use_highlight;
use merlin_ui::motion::use_shown;
use merlin_ui::style::theme;
use merlin_ui::tab_switcher::{self, Layout};

use crate::model::WindowModel;

impl WindowModel {
    fn thumbnail(&self, id: &str) -> Option<String> {
        let tab = self.state().all_tabs().iter().find(|t| t.id == id)?;
        if tab.engine == Some(TabEngine::Webkit) || tab.start == Some(true) {
            return None;
        }
        match self.engine().call(&Call::TabsThumbnail { tab_id: id.to_owned() }) {
            Ok(Answer::Thumbnail(url)) => url,
            _ => None,
        }
    }
}

#[derive(Default)]
struct Thumbnails {
    // An empty slot means the image is in flight or Chromium has none.
    images: HashMap<String, Option<Arc<RenderImage>>>,
    queue: Vec<String>,
    /// How wide they are drawn, in points.
    width: f32,
    scheduled: bool,
}

impl Thumbnails {
    fn keep_visible(&mut self, visible: &[String], window: &mut Window) {
        self.images.retain(|id, image| {
            if visible.contains(id) {
                return true;
            }
            if let Some(image) = image.take() {
                window.drop_image(image).ok();
            }
            false
        });
    }

    /// The engine call is synchronous. Ask for a few cached JPEGs per
    /// frame, after the first paint, starting with the highlighted tab.
    fn schedule(&mut self, model: WeakEntity<WindowModel>, window: &mut Window, cx: &mut Context<Self>) {
        if self.scheduled || self.queue.is_empty() {
            return;
        }
        self.scheduled = true;
        let this = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            let _ = this.update(cx, |this, cx| {
                this.scheduled = false;
                let Some(source) = model.upgrade() else { return };
                if source.read(cx).tab_switcher().is_none() {
                    return;
                }
                for _ in 0..3 {
                    let Some(id) = this.queue.pop() else { break };
                    this.images.insert(id.clone(), None);
                    let Some(url) = source.read(cx).thumbnail(&id) else { continue };
                    let width = this.width;
                    let decode = cx.background_executor().spawn(async move { tab_switcher::thumbnail(&url, width) });
                    cx.spawn(async move |this, cx| {
                        let Some(image) = decode.await else { return };
                        let _ = this.update(cx, |this, cx| {
                            // A tab can leave the grid and come back while
                            // the first decode is still running.
                            if let Some(slot @ None) = this.images.get_mut(&id) {
                                *slot = Some(image);
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                }
                this.schedule(model, window, cx);
            });
        });
    }
}

pub fn overlay(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let open = model.read(cx).shown_switcher().cloned();
    let (leaving, reduce) = (open.is_none(), theme(cx).reduce_motion);
    let fade = (duration::FAST, duration::FAST);
    let (switcher, shown) = use_shown("switcher-shown", open, fade, curve::ENTER, reduce, window, cx)?;
    let bounds = window.viewport_size();
    let selected = switcher.selected as usize;
    let look = crate::prefs::get(cx).ctrl_tab_layout;
    let layout = Layout::new(look, (bounds.width.into(), bounds.height.into()), switcher.tabs.len(), selected);
    let thumbs = window.use_keyed_state("switcher-previews", cx, |window, cx: &mut Context<Thumbnails>| {
        cx.on_release_in(window, |this, window, _| this.keep_visible(&[], window)).detach();
        Thumbnails::default()
    });
    if !leaving {
        thumbs.update(cx, |this, cx| {
            this.width = layout.picture_width();
            this.keep_visible(&switcher.tabs[layout.shown.clone()], window);
            let mut missing: Vec<_> = layout.shown.clone().filter(|&i| !this.images.contains_key(&switcher.tabs[i])).collect();
            missing.sort_unstable_by_key(|i| std::cmp::Reverse(i.abs_diff(selected)));
            this.queue = missing.into_iter().map(|i| switcher.tabs[i].clone()).collect();
            this.schedule(model.downgrade(), window, cx);
        });
    }
    let highlight = use_highlight("switcher-highlight", None, window, cx).keeping_up();
    let pick = model.clone();
    Some(tab_switcher::overlay(
        model.read(cx).state(),
        &switcher,
        &layout,
        &thumbs.read(cx).images,
        |tab| crate::actions::tab_icon(model, tab, cx),
        move |selection, cx| {
            pick.update(cx, |model, cx| {
                if let Some(index) = selection {
                    model.tab_cycle_choose(index, cx);
                } else {
                    model.tab_cycle_cancel(cx);
                }
            });
        },
        &highlight,
        (shown as f32, leaving),
        &theme(cx),
    ))
}
