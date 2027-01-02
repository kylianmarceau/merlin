//! Downloads: every file, not only the recent ones, a page at a time, with
//! what is arriving now at the top. Those that have finished can be picked,
//! pushed aside and put back; the files themselves stay where they are.

use std::rc::Rc;
use std::sync::Arc;

use gpui::{AnyElement, App, Context, SharedString, Task, Window, div, prelude::*};
use merlin_protocol::validate::Answer;
use merlin_protocol::{Call, Download, Request};
use merlin_state::format::download_status;
use merlin_state::library::{DOWNLOAD_PAGE, DownloadPages, Taken};
use merlin_theme::tokens::{geometry, space};
use merlin_ui::button::{Button, ButtonVariant};
use merlin_ui::feedback::{NoticeTone, empty_state, notice};
use merlin_ui::give::{stretchy_rows, use_give};
use merlin_ui::picking::RowEdge;
use merlin_ui::skeleton::ListLight;
use merlin_ui::style::{Radius, pt, theme};
use merlin_ui::waiting::{TilesSize, tiles_while};

use super::shelf::{self, Arrivals, Hand, Opens, Parts, Picked, Rows, Shelf, Slot, bars_of};
use super::{Data, Library, Model, header, load_failed};
use crate::downloads::{Listed, OnRemoved, download_row, file_mark, forgettable};

/// What has been read of the downloads.
#[derive(Default)]
pub(super) struct Files {
    text: String,
    pages: Option<DownloadPages>,
    generation: u64,
    list: Rows,
    /// The rows the list was last drawn with.
    drawn: Vec<String>,
    arrivals: Arrivals,
    loading: bool,
    /// Older ones are being read, to go after those that show.
    appends: bool,
    error: Option<String>,
    /// The snapshot's downloads the full list was last read for.
    live_ids: Option<String>,
    pub debounce: Option<Task<()>>,
}

impl Files {
    /// Another search, or none: the list starts from its top.
    pub fn look_for(&mut self, text: String) {
        self.text = text;
        self.pages = None;
        self.list = Rows::default();
        self.drawn.clear();
    }
}

/// Search the full download history in Chromium, a page at a time.
pub(super) fn load(data: &Data, model: &Model, append: bool, cx: &mut App) {
    let (mine, query, after_id) = data.update(cx, |d, cx| {
        let files = &mut d.files;
        files.generation += 1;
        (files.loading, files.appends) = (true, append);
        files.error = None;
        let after = if append { files.pages.as_ref().and_then(DownloadPages::cursor) } else { None };
        cx.notify();
        (files.generation, files.text.clone(), after)
    });
    let request = Request::DownloadsPage { page_size: DOWNLOAD_PAGE + 1, after_id, query };
    let answer = model.read(cx).engine().clone().request(&request, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        data.update(cx, |d, cx| {
            let files = &mut d.files;
            if files.generation != mine {
                return;
            }
            (files.loading, files.appends) = (false, false);
            match answer {
                Ok(Answer::Downloads(rows)) => {
                    if append {
                        files.arrivals.more(files.drawn.len());
                    }
                    files.pages.get_or_insert_with(DownloadPages::default).receive(rows, append);
                }
                Ok(other) => files.error = Some(format!("downloads.list answered {other:?}")),
                Err(error) => files.error = Some(error.0),
            }
            cx.notify();
        });
    })
    .detach();
}

/// It has finished, one way or another, so the list can do without it.
fn finished(download: &Download, shelf: &Shelf) -> bool {
    forgettable(&download_status(download)) && !shelf.gone(&download.id)
}

/// What the rows picked are, and how they are taken out.
fn gather(shown: &[Arc<Download>], data: &Data, cx: &App) -> Picked {
    let picking = &data.read(cx).shelf.picking;
    let picked: Vec<&Arc<Download>> = shown.iter().filter(|download| picking.has(&download.id)).collect();
    let ids = |of: &mut dyn Iterator<Item = &&Arc<Download>>| of.map(|download| download.id.clone()).collect::<Vec<_>>();
    Picked {
        opens: Opens::Files(ids(&mut picked.iter().filter(|download| download_status(download) == "done"))),
        links: picked.iter().filter_map(|download| download.url.clone()).collect(),
        taken: Some(Taken::Downloads(ids(&mut picked.iter()))),
    }
}

pub(super) fn downloads<T>(library: &Library, model: &Model, window: &mut Window, cx: &mut Context<T>) -> (AnyElement, Hand) {
    let theme = theme(cx);
    let data = library.data.clone();
    let live = model.read(cx).snapshot().map(|s| s.downloads.clone()).unwrap_or_default();
    // The snapshot carries running and recent downloads; the full history
    // comes on request, again whenever a download starts or one is removed.
    let live_ids = live.iter().map(|d| d.id.as_str()).collect::<Vec<_>>().join(",");
    if data.read(cx).files.live_ids.as_deref() != Some(live_ids.as_str()) {
        data.update(cx, |d, _| d.files.live_ids = Some(live_ids));
        load(&data, model, false, cx);
    }
    let (shown, loaded, loading, appends, error, more, searching) = {
        let files = &data.read(cx).files;
        let empty = DownloadPages::default();
        let pages = files.pages.as_ref().unwrap_or(&empty);
        let shown: Rc<[Arc<Download>]> = pages.shown(&live, &files.text).into();
        let searching = !files.text.is_empty();
        (shown, files.pages.is_some(), files.loading, files.appends, files.error.clone(), pages.more, searching)
    };
    let none = shown.iter().all(|download| data.read(cx).shelf.gone(&download.id));
    let mut list: Vec<AnyElement> = Vec::new();
    match &error {
        Some(error) if shown.is_empty() => {
            let (retry, retry_model) = (data.clone(), model.clone());
            let again = move |cx: &mut App| load(&retry, &retry_model, false, cx);
            list.push(load_failed("your downloads", error.clone(), again, window, cx));
        }
        Some(error) => {
            let words = format!("Older downloads couldn’t be loaded: {error}");
            let says = notice("downloads-error", NoticeTone::Error, words, window, cx);
            list.push(div().px(pt(space::LG)).pb(pt(space::SM)).child(says).into_any_element());
        }
        None if loaded && none => {
            let title = if searching { "No downloads match" } else { "No downloads" };
            let detail = (!searching).then(|| "Files you download appear here.".into());
            list.push(empty_state("arrow.down.to.line", title, detail, None, window, cx).into_any_element());
        }
        None => {}
    }
    let waiting = loading && !loaded && shown.is_empty();
    let bars = data.update(cx, |d, cx| d.files.arrivals.bars(waiting, window, cx)).then(|| {
        let light = ListLight::now("downloads-light", window, cx);
        let rows = shelf::standing(&light, geometry::PANEL_ROW_INSET + geometry::PANEL_ROW_PADDING, geometry::FILE_ICON, &theme);
        div().absolute().inset_0().overflow_hidden().child(light.frame()).children(rows).into_any_element()
    });
    let waits = tiles_while("downloads-older", appends, TilesSize::Large, window, cx);
    let foot = more || waits.is_some();
    let rows = data.update(cx, |d, _| {
        let now: Vec<String> = shown.iter().map(|download| download.id.clone()).collect();
        if d.files.drawn != now {
            d.files.list.change(&d.files.drawn, &now);
            d.files.drawn = now;
        }
        d.files.list.state(shown.len() + usize::from(foot))
    });
    let hand = {
        let (order, row_at, picked) = (data.clone(), data.clone(), data.clone());
        let (of_order, of_row, of_picked) = (shown.clone(), shown.clone(), shown.clone());
        Hand {
            rows: rows.clone(),
            order: Rc::new(move |cx| {
                let shelf = &order.read(cx).shelf;
                of_order.iter().filter(|download| finished(download, shelf)).map(|download| download.id.clone()).collect()
            }),
            row_at: Rc::new(move |at, cx| {
                let shelf = &row_at.read(cx).shelf;
                of_row.get(at).filter(|download| finished(download, shelf)).map(|download| download.id.clone())
            }),
            gather: Rc::new(move |cx| gather(&of_picked, &picked, cx)),
        }
    };
    let refresh: OnRemoved = {
        let (data, model) = (data.clone(), model.clone());
        Rc::new(move |cx| load(&data, &model, false, cx))
    };
    let (row_data, row_model, row_hand, row_shown) = (data.clone(), model.clone(), hand.clone(), shown.clone());
    let give = use_give("library-downloads-give", &rows, window, cx);
    let row_of = move |index: usize, window: &mut Window, cx: &mut App| {
        let Some(download) = row_shown.get(index) else {
            if let Some(waits) = tiles_while("downloads-older", appends, TilesSize::Large, window, cx) {
                return div().flex().justify_center().p(pt(space::MD)).child(waits).into_any_element();
            }
            let (data, model) = (row_data.clone(), row_model.clone());
            return Button::new("downloads-older-button", "Show Older")
                .variant(ButtonVariant::Ghost)
                .disabled(loading)
                .on_click(move |_, _, cx| load(&data, &model, true, cx))
                .into_any_element();
        };
        let on_removed = (!live.iter().any(|item| item.id == download.id)).then(|| refresh.clone());
        let row = listed_row(&row_data, &row_model, &row_hand, &row_shown, index, on_removed, window, cx);
        let (down, strength) = row_data.read(cx).files.arrivals.rise(index, theme.reduce_motion, window);
        // A list's row is otherwise only as wide as what it holds.
        let row = div().w_full().flex().flex_col().child(row);
        if strength >= 1.0 { row.into_any_element() } else { row.relative().top(pt(down)).opacity(strength).into_any_element() }
    };
    let scroll = give.around(gpui::list(rows, stretchy_rows(row_of)).size_full().pb(pt(super::FOOT)));
    let folder = model.clone();
    let open_folder = Button::new("library-open-folder", "Open Folder")
        .icon("folder")
        .on_click(move |_, _, cx| folder.update(cx, |model, cx| _ = model.run(Call::DownloadsOpenFolder {}, cx)));
    let body = shelf::body("library-downloads", scroll, bars.into_iter().collect(), &data, model, &hand, window, cx);
    let all = div()
        .size_full()
        .flex()
        .flex_col()
        .child(header(&library.downloads_field, Some(open_folder.into_any_element())))
        .children(list)
        .child(body)
        .into_any_element();
    (all, hand)
}

/// A download as the panel under its button shows it, with what the
/// Library's rows can do.
#[allow(clippy::too_many_arguments, reason = "where the row is, and what it can do")]
fn listed_row(
    data: &Data,
    model: &Model,
    hand: &Hand,
    shown: &[Arc<Download>],
    at: usize,
    on_removed: Option<OnRemoved>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let download = shown[at].as_ref().clone();
    let d = data.read(cx);
    let can = forgettable(&download_status(&download));
    let next = |mut others: Box<dyn Iterator<Item = &Arc<Download>> + '_>| {
        others.find(|other| !d.shelf.gone(&other.id)).map(|other| other.id.clone())
    };
    let (above, below) = (next(Box::new(shown[..at].iter().rev())), next(Box::new(shown[at + 1..].iter())));
    let arriving = d.files.arrivals.row(at, theme(cx).reduce_motion);
    let taken = can.then(|| Taken::Downloads(vec![download.id.clone()]));
    // A file that is there is dragged out of the window instead.
    let drags = download_status(&download) == "done" && download.path.as_ref().is_some_and(|path| !path.is_empty());
    let slot = Slot {
        id: format!("library-download-{}", download.id),
        pick: can.then(|| download.id.clone()),
        joined: d.joined(above.as_deref(), below.as_deref()),
        take: taken.clone(),
        title: if download.name.is_empty() { "this download".to_owned() } else { download.name.clone() },
        by_hand: (!drags).then_some(geometry::PANEL_ROW_INSET + geometry::PANEL_ROW_PADDING + geometry::FILE_ICON + space::XS),
        edge: RowEdge { inset: geometry::PANEL_ROW_INSET, round: Radius::BubbleRow },
        arriving,
    };
    let mark = file_mark(&download, window, cx);
    let (row_data, row_model) = (data.clone(), model.clone());
    let draw = move |parts: Parts, window: &mut Window, cx: &mut App| {
        let (title, detail) = bars_of(at);
        let forget = taken.map(|taken| -> OnRemoved {
            let (data, model) = (row_data.clone(), row_model.clone());
            Rc::new(move |cx| shelf::take(&data, &model, taken.clone(), 1, false, cx))
        });
        let listed = Listed {
            mark: Some(parts.mark),
            pick: parts.pick,
            arriving: Some((parts.arriving, title, detail)),
            on_removed,
            on_forget: forget,
        };
        download_row(&row_model, download, listed, window, cx)
    };
    shelf::slot(slot, mark, data, model, hand, window, cx, Box::new(draw))
}

/// The words the sheet's badge has for it, if anything is arriving.
pub(super) fn arriving(model: &Model, cx: &App) -> Option<SharedString> {
    let snapshot = model.read(cx).snapshot()?;
    let running = snapshot.downloads.iter().filter(|d| d.state == merlin_protocol::DownloadState::Progress).count();
    (running > 0).then(|| running.to_string().into())
}
