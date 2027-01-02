//! The part of a thing that has been filled, drawn over the rest of it.

use gpui::{
    AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels,
    Window,
};

/// `child`, drawn only from its left edge to `share` of its width. It takes
/// up its whole room, so what is drawn twice lies on top of itself.
pub(crate) struct Part {
    child: AnyElement,
    share: f32,
}

pub(crate) fn part(child: impl IntoElement, share: f32) -> Part {
    Part { child: child.into_any_element(), share: share.clamp(0.0, 1.0) }
}

impl Element for Part {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        mut bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        bounds.size.width *= self.share;
        let child = &mut self.child;
        window.with_content_mask(Some(ContentMask { bounds }), |window| child.paint(window, cx));
    }
}
