//! Two sculpted keys. Their rims stay put while the faces travel, so
//! typing never shifts the surrounding page or the hit target.

use gpui::{
    AnyElement, App, CursorStyle, Entity, Focusable, ImageSource, Img, MouseButton, ObjectFit, Window, div, img, prelude::*,
};
use merlin_theme::Mode;
use merlin_theme::space_tint::SpaceTint;
use merlin_theme::tokens::{font, keycap as key};
use merlin_ui::artwork::picture_in_space;
use merlin_ui::field::TextField;
use merlin_ui::press::Interaction;
use merlin_ui::style::{Tokens, Weight, pt, theme};

use crate::address_field::OnEdit;
use merlin_ui::spread::Worn;

// Transparent 2× layers rendered from the Keycap study, with the input
// omitted. At full size the two keys are 478×84 and 88×84, 8 points apart.
type Art = (&'static str, &'static [u8]);
const SPACE_BASE: Art = ("keycap-space-base", include_bytes!("art/keycap/space-base.png"));
const SPACE_FACE: Art = ("keycap-space-face", include_bytes!("art/keycap/space-face.png"));
const LOUPE: Art = ("keycap-loupe", include_bytes!("art/keycap/loupe.png"));
const DARK_BASE: Art = ("keycap-space-base-dark", include_bytes!("art/keycap/space-base-dark.png"));
const DARK_FACE: Art = ("keycap-space-face-dark", include_bytes!("art/keycap/space-face-dark.png"));
const DARK_LOUPE: Art = ("keycap-loupe-dark", include_bytes!("art/keycap/loupe-dark.png"));
const GO_BASE: Art = ("keycap-go-base", include_bytes!("art/keycap/go-base.png"));
const BLANK: Art = ("keycap-blank", include_bytes!("art/keycap/go-blank.png"));
// The tulip on it, in 17 pictures from a bud to a little past open.
const TULIP: Art = ("keycap-tulip", include_bytes!("art/keycap/tulip.png"));
const RETURN: Art = ("keycap-return", include_bytes!("art/keycap/go-return.png"));

/// The tulip moulded into the key, `open` so far: 0 is a bud, 1 the logo.
fn legend(open: f32, scale: f32, window: &mut Window, cx: &mut App) -> Option<gpui::Div> {
    let step = (open / key::TULIP_STEP).round().clamp(0., key::TULIP_STEPS - 1.);
    let side = key::TULIP * scale;
    let art = layer(TULIP, SpaceTint::GREY, window, cx)?;
    let left = (key::GO_WIDTH - key::TULIP) / 2. * scale;
    Some(
        div()
            .absolute()
            .left(pt(left))
            .top(pt(key::TULIP_TOP * scale))
            .size(pt(side))
            .overflow_hidden()
            .child(art.absolute().top_0().left(pt(-step * side)).h(pt(side)).w(pt(key::TULIP_STEPS * side))),
    )
}

pub(super) fn height(width: f32) -> f32 {
    (width * key::HEIGHT / key::WIDTH).round().clamp(key::MIN_HEIGHT, key::HEIGHT)
}

fn layer((name, bytes): Art, tint: SpaceTint, window: &mut Window, cx: &mut App) -> Option<Img> {
    picture_in_space(name, bytes, tint, window, cx).map(|image| img(ImageSource::Render(image)).object_fit(ObjectFit::Fill))
}

/// A face in the Space's hue, the next one coming in over the last. It is
/// solid, so nothing shows through the two meanwhile.
fn face(art: Art, worn: &Worn<SpaceTint>, window: &mut Window, cx: &mut App) -> Vec<Img> {
    let mut faces: Vec<Img> = layer(art, worn.under, window, cx).into_iter().collect();
    for (tint, comes) in &worn.over {
        faces.extend(layer(art, *tint, window, cx).map(|image| image.opacity(comes.midway())));
    }
    faces
}

// The base art has room on each side for its shadow. Keep that bleed
// outside the key so the full visible face remains clickable.
//
// Two shadows at once would be too dark, so a base changes hue half way.
fn base(
    art: Art,
    worn: &Worn<SpaceTint>,
    (width, natural_width): (f32, f32),
    scale: f32,
    window: &mut Window,
    cx: &mut App,
) -> Option<Img> {
    let bleed = key::BLEED_SIDE * width / natural_width;
    let tint = worn.as_one(|tint| *tint, |under, next, comes| if comes.midway() < 0.5 { under } else { next });
    layer(art, tint, window, cx).map(|image| {
        image
            .absolute()
            .top(pt(-key::BLEED_TOP * scale))
            .left(pt(-bleed))
            .w(pt(width + 2.0 * bleed))
            .h(pt(key::BASE_HEIGHT * scale))
    })
}

#[allow(clippy::too_many_arguments, reason = "the design's facts, each read once")]
pub(super) fn render(
    field: &Entity<TextField>,
    ready: bool,
    on_go: OnEdit,
    worn: &Worn<SpaceTint>,
    width: f32,
    press: f32,
    open: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (rim, surface, loupe) = match theme(cx).mode {
        Mode::Light => (SPACE_BASE, SPACE_FACE, LOUPE),
        Mode::Dark => (DARK_BASE, DARK_FACE, DARK_LOUPE),
    };
    let h = height(width);
    let scale = h / key::HEIGHT;
    let go_width = (key::GO_WIDTH * scale).round();
    let space_width = (width - go_width - (key::KEY_GAP * scale).round()).max(0.0);
    let compact = width < key::COMPACT_WIDTH;
    let font_size = (key::TYPE_SIZE * scale).round().max(font::size::CALLOUT);
    let inset = if compact { key::COMPACT_INSET } else { (key::INSET * scale).round() };
    let focus = field.focus_handle(cx);
    let search_focus = focus.clone();
    let space = div()
        .id("keycap-space")
        .group("keycap-space")
        .relative()
        .flex_none()
        .w(pt(space_width))
        .h(pt(h))
        .cursor(CursorStyle::IBeam)
        .on_mouse_down(MouseButton::Left, move |_, window, cx| window.focus(&search_focus, cx))
        .children(base(rim, worn, (space_width, key::SPACE_WIDTH), scale, window, cx))
        .child(
            div()
                .id("keycap-surface")
                .absolute()
                .left_0()
                .top(pt(key::TYPE_TRAVEL * scale * press))
                .group_active("keycap-space", |face| face.top(pt(key::PRESS_TRAVEL * scale)))
                .size_full()
                .flex()
                .flex_row()
                .items_center()
                .px(pt(inset))
                .pb(pt(key::FACE_BOTTOM * scale))
                .gap(pt(key::LOUPE_GAP * scale))
                .children(face(surface, worn, window, cx).into_iter().map(|image| image.absolute().inset_0().size_full()))
                .when(!compact, |face| {
                    face.children(
                        layer(loupe, *worn.last(), window, cx).map(|image| image.flex_none().size(pt(key::LOUPE * scale))),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_size(pt(font_size))
                        .weight(Weight::Medium)
                        .line_height(pt(font_size + key::LEADING))
                        .child(field.clone()),
                ),
        );

    let id = gpui::ElementId::from("start-go");
    let interaction = Interaction::of(&id, window, cx);
    let travel = if interaction.pressed(cx) {
        key::PRESS_TRAVEL
    } else if ready && interaction.hovered(cx) {
        key::HOVER_TRAVEL
    } else {
        0.0
    };
    let go = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label("Go")
        .aria_disabled(!ready)
        .relative()
        .flex_none()
        .w(pt(go_width))
        .h(pt(h))
        .when(ready, |key| key.cursor_pointer())
        .children(base(GO_BASE, worn, (go_width, key::GO_WIDTH), scale, window, cx))
        .child(
            div()
                .absolute()
                .left_0()
                .top(pt(travel * scale))
                .size_full()
                .children(
                    face(if ready { RETURN } else { BLANK }, worn, window, cx)
                        .into_iter()
                        .map(|image| image.absolute().inset_0().size_full()),
                )
                .when(!ready, |face| face.children(legend(open, scale, window, cx))),
        )
        .on_click(move |_, window, cx| {
            if ready {
                on_go(window, cx);
            } else {
                window.focus(&focus, cx);
            }
        });
    div()
        .flex()
        .flex_row()
        .flex_none()
        .justify_between()
        .w(pt(width))
        .h(pt(h))
        .child(space)
        .child(interaction.wire(go, ready))
        .into_any_element()
}
