//! Translating the page in front: seeing what it is written in, offering a
//! translation, and keeping its words translated while it is looked at. The
//! page's side is `resources/Translation/page.js`, the translator's
//! [`crate::translator`].

use std::collections::HashMap;

use futures::channel::oneshot;
use gpui::{App, AsyncApp, Context, Entity, SharedString, Task, WeakEntity};
use merlin_protocol::{Answer, Request, TabEngine};
use merlin_state::page_controls::{plain_host, web_host};
use merlin_state::prefs::SimpleKey;
use merlin_state::translation::{
    Offer, PageLook, Pair, Phase, Translation, TranslationRules, Trouble, language_name, offer, page_language,
};
use merlin_theme::motion::duration;
use merlin_ui::menu::{MenuItem, show_menu};

use crate::model::WindowModel;
use crate::translator;

const PAGE: &str = include_str!("../../../resources/Translation/page.js");

/// A tab's page.
#[derive(Debug, Default)]
struct TabPage {
    /// The address its language was looked at on, until it loads again.
    seen: Option<String>,
    loading: bool,
    page: Option<Translation>,
    /// The site it was translated on: its next page there follows, and a pill
    /// closed there stays closed.
    kept: Option<Kept>,
}

#[derive(Clone, Debug, PartialEq)]
struct Kept {
    host: String,
    from: &'static str,
    /// The language chosen for it, or none once its original was wanted.
    to: Option<&'static str>,
    closed: bool,
}

/// What a window knows of its pages' languages.
#[derive(Debug, Default)]
pub struct Translations {
    tabs: HashMap<String, TabPage>,
    /// The look at the page in front, at which tab and address, and whether
    /// it was still loading.
    looking: Option<((String, String, bool), Task<()>)>,
    /// What translates the page in front, and whose it is.
    work: Option<(String, Task<()>)>,
}

/// What the page has for the translator, as it answers.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct Taken {
    units: Vec<(u64, String)>,
    done: usize,
    near: usize,
    far: usize,
    /// It isn't being translated any more.
    off: bool,
    error: Option<String>,
}

/// Runs Merlin's own script in a tab's page: the text it came to, if any.
async fn run(model: &WeakEntity<WindowModel>, tab: &str, script: String, cx: &mut AsyncApp) -> Option<String> {
    enum Asked {
        Chromium(Task<Option<String>>),
        WebKit(oneshot::Receiver<String>),
    }
    let asked = model
        .update(cx, |model, cx| {
            let engine = model.snapshot()?.tabs.iter().find(|other| other.id == tab)?.engine;
            if engine == Some(TabEngine::Webkit) {
                let (say, said) = oneshot::channel();
                merlin_macos::webkit::run(tab, &script, move |text| {
                    let _ = say.send(text);
                });
                return Some(Asked::WebKit(said));
            }
            let answer = model.engine().clone().request(&Request::PagesRun { tab_id: tab.to_owned(), script }, cx);
            Some(Asked::Chromium(cx.background_executor().spawn(async move {
                match answer.await {
                    Ok(Answer::Page(serde_json::Value::String(text))) => Some(text),
                    _ => None,
                }
            })))
        })
        .ok()??;
    let text = match asked {
        Asked::Chromium(answer) => answer.await,
        Asked::WebKit(answer) => answer.await.ok(),
    };
    text.filter(|text| !text.is_empty())
}

/// Asks the page's script, if it is there.
async fn ask(
    model: &WeakEntity<WindowModel>,
    tab: &str,
    act: &str,
    given: &serde_json::Value,
    cx: &mut AsyncApp,
) -> Option<Taken> {
    let script = format!("globalThis.merlinTranslation ? merlinTranslation({act:?}, {given}) : ''");
    let taken: Taken = serde_json::from_str(&run(model, tab, script, cx).await?).ok()?;
    if let Some(error) = &taken.error {
        log::warn!("translation in the page: {error}");
        return None;
    }
    (!taken.off).then_some(taken)
}

async fn look(model: &WeakEntity<WindowModel>, tab: &str, cx: &mut AsyncApp) -> Option<PageLook> {
    let text = run(model, tab, format!("{PAGE}\nmerlinTranslation('look')"), cx).await?;
    serde_json::from_str(&text).ok()
}

fn spoken() -> Vec<String> {
    merlin_macos::system::preferred_languages()
}

/// Changes what was chosen about translating.
pub fn change_rules(cx: &mut App, edit: impl FnOnce(&mut TranslationRules)) {
    crate::prefs::set(cx, SimpleKey::translation, |prefs| edit(&mut prefs.translation));
}

impl WindowModel {
    /// The page in front, as the pill and the page controls show it.
    pub fn translation(&self) -> Option<&Translation> {
        self.translations.tabs.get(&self.active_tab()?.id)?.page.as_ref()
    }

    fn translated_tab(&mut self, tab: &str) -> &mut TabPage {
        self.translations.tabs.entry(tab.to_owned()).or_default()
    }

    /// After each change of the tabs: looks at a page that has settled, and
    /// keeps the one in front translated.
    pub(crate) fn heed_translation(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot().cloned() else { return };
        self.translations.tabs.retain(|id, _| snapshot.tabs.iter().any(|tab| tab.id == *id));
        let Some(tab) = snapshot.active_tab() else { return };
        if self.translations.work.as_ref().is_some_and(|(id, _)| *id != tab.id) {
            // It goes on when the tab is in front again.
            self.translations.work = None;
        }
        let web = tab.start != Some(true) && tab.crashed != Some(true) && web_host(&tab.url).is_some();
        let known = self.translated_tab(&tab.id);
        let (began, ended) = (tab.loading && !known.loading, !tab.loading && known.loading);
        known.loading = tab.loading;
        let moved = known.seen.as_ref().is_some_and(|seen| *seen != tab.url);
        if began || ended || moved || !web {
            known.seen = None;
        }
        if (began || (moved && tab.loading) || !web) && known.page.take().is_some() {
            self.translations.work = None;
            cx.notify();
        }
        if !web {
            self.translations.looking = None;
            return;
        }
        let known = self.translated_tab(&tab.id);
        if known.seen.is_some() {
            let going = known.page.as_ref().map(|page| (page.phase.clone(), page.from, page.to));
            if let Some((Phase::Done | Phase::Working(_) | Phase::Getting { .. }, from, to)) = going
                && self.translations.work.is_none()
            {
                self.work_on(tab.id.clone(), from, to, cx);
            }
            return;
        }
        let at = (tab.id.clone(), tab.url.clone(), tab.loading);
        if self.translations.looking.as_ref().is_some_and(|(looking, _)| *looking == at) {
            return;
        }
        // Some pages load for as long as they are open: those are looked at too.
        let settles = if tab.loading { duration::PAGE_LOADS } else { duration::PAGE_SETTLES };
        let (id, url) = (tab.id.clone(), tab.url.clone());
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(settles).await;
            let look = look(&this, &id, cx).await;
            let _ = this.update(cx, |this, cx| {
                this.translations.looking = None;
                this.translated_tab(&id).seen = Some(url.clone());
                if let Some(look) = look {
                    this.saw(&id, &url, &look, cx);
                }
            });
        });
        self.translations.looking = Some((at, task));
    }

    /// What a page is written in is known: offers a translation, or starts it.
    fn saw(&mut self, tab: &str, url: &str, look: &PageLook, cx: &mut Context<Self>) {
        let host = web_host(url).unwrap_or_default();
        let known = self.translated_tab(tab);
        if look.on {
            // It went on to another address without loading, translated as it is.
            if let (None, Some(Kept { from, to: Some(to), closed, .. })) = (&known.page, &known.kept) {
                known.page = Some(Translation { from, to, phase: Phase::Done, closed: *closed });
                cx.notify();
            }
            return self.heed_translation(cx);
        }
        let reads = merlin_macos::translation::language(&look.words);
        let from = page_language(look, reads.as_ref().map(|(code, sure)| (code.as_str(), *sure)));
        let known = self.translated_tab(tab);
        if known.page.as_ref().is_some_and(|page| Some(page.from) == from && matches!(page.phase, Phase::Getting { .. })) {
            // It has yet to begin, and will find the page as it is then.
            return;
        }
        self.translations.work = None;
        let Some((from, models)) = from.zip(translator::models(cx)) else {
            self.translated_tab(tab).page = None;
            return cx.notify();
        };
        let (prefs, spoken) = (crate::prefs::get(cx), spoken());
        let known = self.translated_tab(tab);
        known.kept = known.kept.take().filter(|kept| kept.host == plain_host(&host) && kept.from == from);
        let kept = known.kept.clone();
        let offered = offer(from, &host, look.refuses, (&prefs.translation, prefs.offer_translation), &spoken, &models);
        let to = kept.as_ref().and_then(|kept| kept.to).unwrap_or_else(|| prefs.translation.target(&spoken, &models));
        let closed = offered == Offer::Nothing || kept.as_ref().is_some_and(|kept| kept.closed);
        known.page = models.route(from, to).map(|_| Translation { from, to, phase: Phase::Offered, closed });
        cx.notify();
        let starts = kept.is_some_and(|kept| kept.to.is_some()) || offered == Offer::Translate;
        if known.page.is_some() && starts {
            known.kept = Some(Kept { host: plain_host(&host).to_owned(), from, to: Some(to), closed });
            self.work_on(tab.to_owned(), from, to, cx);
        }
    }

    /// Translates the page in front, to `to` or the language it was offered in.
    pub(crate) fn translate_page(&mut self, to: Option<&'static str>, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab().cloned() else { return };
        let Some(page) = self.translated_tab(&tab.id).page.clone() else { return };
        let (to, host) = (to.unwrap_or(page.to), web_host(&tab.url).unwrap_or_default());
        self.translated_tab(&tab.id).kept =
            Some(Kept { host: plain_host(&host).to_owned(), from: page.from, to: Some(to), closed: false });
        if page.to != to && page.phase == Phase::Done {
            // From its own words, not from the first translation's.
            self.translations.work = None;
            let (id, from) = (tab.id.clone(), page.from);
            let task = cx.spawn(async move |this, cx| {
                ask(&this, &id, "stop", &serde_json::Value::Null, cx).await;
                let _ = this.update(cx, |this, cx| {
                    this.translations.work = None;
                    this.work_on(id, from, to, cx);
                });
            });
            self.translations.work = Some((tab.id.clone(), task));
            return;
        }
        self.work_on(tab.id.clone(), page.from, to, cx);
    }

    /// The page as it was written, or the end of what is still under way.
    pub(crate) fn show_original(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab().map(|tab| tab.id.clone()) else { return };
        self.translations.work = None;
        translator::stop_fetching(cx);
        let known = self.translated_tab(&tab);
        if let Some(kept) = &mut known.kept {
            kept.to = None;
        }
        if let Some(page) = &mut known.page {
            page.phase = Phase::Offered;
        }
        cx.notify();
        cx.spawn(async move |this, cx| ask(&this, &tab, "stop", &serde_json::Value::Null, cx).await).detach();
    }

    /// Closes the pill, for as long as the tab is on the site.
    pub(crate) fn close_translation(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab().cloned() else { return };
        let host = web_host(&tab.url).unwrap_or_default();
        let known = self.translated_tab(&tab.id);
        let Some(page) = &mut known.page else { return };
        page.closed = true;
        let to = (page.phase == Phase::Done).then_some(page.to);
        known.kept = Some(Kept { host: plain_host(&host).to_owned(), from: page.from, to, closed: true });
        cx.notify();
    }

    fn say_phase(&mut self, tab: &str, phase: Phase, cx: &mut Context<Self>) {
        if let Some(page) = &mut self.translated_tab(tab).page
            && page.phase != phase
        {
            page.phase = phase;
            cx.notify();
        }
    }

    fn work_on(&mut self, tab: String, from: &'static str, to: &'static str, cx: &mut Context<Self>) {
        let known = self.translated_tab(&tab);
        let Some(page) = &mut known.page else { return };
        page.to = to;
        if page.phase != Phase::Done {
            page.phase = Phase::Working(0.0);
        }
        cx.notify();
        let id = tab.clone();
        let task = cx.spawn(async move |this, cx| {
            let worked = work(&this, &id, from, to, cx).await;
            let _ = this.update(cx, |this, cx| {
                if this.translations.work.as_ref().is_some_and(|(working, _)| *working == id) {
                    this.translations.work = None;
                }
                match worked {
                    // The page is gone; the next one is looked at by itself.
                    Ok(()) => {}
                    Err(trouble) => {
                        this.say_phase(&id, Phase::Failed(trouble), cx);
                        cx.spawn(async move |this, cx| ask(&this, &id, "stop", &serde_json::Value::Null, cx).await).detach();
                    }
                }
            });
        });
        self.translations.work = Some((tab, task));
    }
}

/// Translates what shows of the page, then what comes into view, for as long
/// as the page is there.
async fn work(model: &WeakEntity<WindowModel>, tab: &str, from: &str, to: &str, cx: &mut AsyncApp) -> Result<(), Trouble> {
    let say = |phase: Phase, cx: &mut App| {
        let _ = model.update(cx, |model, cx| model.say_phase(tab, phase, cx));
    };
    let route: Vec<Pair> = translator::ready(from, to, |got, total, cx| say(Phase::Getting { got, total }, cx), cx).await?;
    let mut first = model
        .update(cx, |model, _| model.translated_tab(tab).page.as_ref().is_some_and(|page| page.phase != Phase::Done))
        .unwrap_or(false);
    if first {
        cx.update(|cx| say(Phase::Working(0.0), cx));
    }
    let Some(mut taken) = ask(model, tab, "start", &serde_json::Value::Null, cx).await else { return Err(Trouble::Work) };
    loop {
        let mut translated = Vec::new();
        if taken.units.is_empty() {
            if std::mem::take(&mut first) {
                cx.update(|cx| say(Phase::Done, cx));
            }
            let seen = model.update(cx, |model, _| model.state().ambient_motion).unwrap_or(false);
            let wait = match (seen, taken.far) {
                (false, _) => duration::TRANSLATION_ASIDE,
                (true, 0) => duration::TRANSLATION_WATCH,
                (true, _) => duration::TRANSLATION_NEXT,
            };
            cx.background_executor().timer(wait).await;
        } else {
            if first {
                let share = taken.done as f32 / (taken.done + taken.near).max(1) as f32;
                cx.update(|cx| say(Phase::Working(share), cx));
            }
            let (ids, texts): (Vec<u64>, Vec<String>) = std::mem::take(&mut taken.units).into_iter().unzip();
            translated = ids.into_iter().zip(translator::translate(&route, texts, cx).await?).collect();
        }
        match ask(model, tab, "next", &serde_json::json!(translated), cx).await {
            Some(next) => taken = next,
            None => return Ok(()),
        }
    }
}

const ALWAYS: &str = "always";
const NEVER: &str = "never";
const SITE: &str = "site";

/// The pill's menu: always or never this language, never here, or into
/// another language.
pub fn options(model: &Entity<WindowModel>, cx: &mut App) {
    let Some((page, host, private)) = ({
        let model = model.read(cx);
        let private = model.snapshot().is_some_and(|snapshot| snapshot.private);
        let host = model.active_tab().and_then(|tab| web_host(&tab.url));
        model.translation().cloned().zip(host).map(|(page, host)| (page, plain_host(&host).to_owned(), private))
    }) else {
        return;
    };
    let from = language_name(page.from);
    let always = crate::prefs::get(cx).translation.always.iter().any(|code| code == page.from);
    let mut items = vec![MenuItem::action(ALWAYS, format!("Always translate {from}")).checked(always)];
    // A site seen in a private window isn't written down.
    if !private {
        items.push(MenuItem::action(SITE, format!("Never on {host}")));
    }
    items.push(MenuItem::action(NEVER, format!("Never offer {from}")));
    items.push(MenuItem::Separator);
    items.push(languages("Translate to another language", &page, cx));
    let model = model.clone();
    show_menu(items, move |chosen, cx| choose(&model, &page, &host, always, chosen, cx), cx);
}

/// Every language `page` can be read in, as a submenu.
fn languages(title: &'static str, page: &Translation, cx: &mut App) -> MenuItem {
    let targets = translator::models(cx).map(|models| models.targets()).unwrap_or_default();
    let children = targets
        .into_iter()
        .filter(|(code, _)| *code != page.from)
        .map(|(code, name)| MenuItem::action(code, name).checked(code == page.to && page.phase == Phase::Done))
        .collect();
    MenuItem::Submenu { title: title.into(), children, enabled: true, symbol: None }
}

fn choose(model: &Entity<WindowModel>, page: &Translation, host: &str, always: bool, chosen: Option<SharedString>, cx: &mut App) {
    let from = page.from;
    match chosen.as_deref() {
        None => {}
        Some(ALWAYS) => {
            change_rules(cx, |rules| rules.set_always(from, !always));
            if !always && page.phase == Phase::Offered {
                model.update(cx, |model, cx| model.translate_page(None, cx));
            }
        }
        Some(NEVER) => {
            change_rules(cx, |rules| rules.set_never(from, true));
            model.update(cx, |model, cx| model.close_translation(cx));
        }
        Some(SITE) => {
            change_rules(cx, |rules| rules.set_site(host, true));
            model.update(cx, |model, cx| model.close_translation(cx));
        }
        Some(code) => {
            let to = merlin_state::translation::language(code);
            model.update(cx, |model, cx| model.translate_page(to, cx));
        }
    }
}
