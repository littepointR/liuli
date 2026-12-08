use liuli::prelude::*;
use std::{cell::RefCell, marker::PhantomData};

/// These routed demos run resolve_layout once per full layout pass.
#[derive(Default)]
pub struct Calls {
    pub layout_passes: u32,
    pub model_paints: Vec<Key>,
    pub messages: Vec<String>,
}
thread_local! { static CALLS: RefCell<Calls> = RefCell::new(Calls::default()); }
pub fn take() -> Calls {
    CALLS.take()
}
pub struct Counted<A>(PhantomData<A>);
macro_rules! delegate {
    ($(fn $name:ident($($param:ident: $ty:ty),*) $(-> $result:ty)?;)*) => {
        $(fn $name($($param: $ty),*) $(-> $result)? {A::$name($($param),*)})*
    };
}
impl<A: super::Observe> App for Counted<A> {
    type Model = A::Model;
    type ViewState = A::ViewState;
    type Msg = A::Msg;
    const OUTPUT_VIEW: Option<OutputView<A::Model, A::ViewState>> = A::OUTPUT_VIEW;
    const ADAPTIVE_LAYOUT: bool = A::ADAPTIVE_LAYOUT;
    const NESTED_SCROLL: bool = A::NESTED_SCROLL;
    fn update(model: &mut A::Model, msg: A::Msg, now: InstantMs) -> Change {
        CALLS.with_borrow_mut(|c| c.messages.push(A::message(&msg)));
        A::update(model, msg, now)
    }
    fn resolve_layout(model: &mut Self::Model, layout: &mut LayoutContext<'_>) -> bool {
        CALLS.with_borrow_mut(|c| c.layout_passes += 1);
        A::resolve_layout(model, layout)
    }
    fn paint_model(
        model: &A::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        CALLS.with_borrow_mut(|c| c.model_paints.push(key));
        A::paint_model(model, key, props, canvas)
    }
    delegate! {
        fn on_action(model: &Self::Model, event: UiAction) -> Option<Self::Msg>;
        fn custom_view_sources(_model: &Self::Model, key: Key) -> u32;
        fn layout_committed(model: &mut Self::Model) ;
        fn local_back(model: &Self::Model, focus: Option<Key>) -> Option<Self::Msg>;
        fn animations(model: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn liuli::core::animation::Animation)) ;
        fn animation_change(key: Key) -> Change;
        fn animation_paints_only(key: Key) -> bool;
        fn on_focus_lost(model: &mut Self::Model, page: u8, key: Key, next: Option<Key>, now: InstantMs) -> Option<Change>;
        fn text_target_for_focus(model: &Self::Model, focused: Key) -> Key;
        fn accepts_text(model: &Self::Model, key: Key) -> bool;
        fn on_text(model: &Self::Model, key: Key, input: liuli::core::input::TextInput<'_>) -> Option<Self::Msg>;
        fn update_text(model: &mut Self::Model, key: Key, input: liuli::core::input::TextInput<'_>, now: InstantMs) -> Option<Change>;
        fn measure_custom(model: &Self::Model, key: Key, font: FontId, available: liuli::core::geometry::Size, metrics: liuli::core::part_style::PartMetrics) -> liuli::core::geometry::Size;
        fn paint_custom(key: Key, props: &StoredProps, canvas: &mut liuli::core::paint::WidgetCanvas<'_>) -> Result<(), BuildError>;
        fn paint_override(model: &Self::Model, key: Key, kind: NodeKind, props: &StoredProps, state: PaintState, canvas: &mut liuli::core::paint::WidgetCanvas<'_>) -> Result<PaintOverride, BuildError>;
        fn on_pointer(model: &Self::Model, key: Key, event: PointerEvent) -> Option<Self::Msg>;
        fn layout_custom(model: &Self::Model, key: Key, child_sizes: &[Size], available: Size, out_rects: &mut [Rect]) -> Size;
        fn accepts_transform(model: &Self::Model, key: Key) -> bool;
        fn on_transform(model: &Self::Model, key: Key, gesture: liuli::core::input::TransformGesture) -> Option<Self::Msg>;
        fn on_scroll(model: &Self::Model, key: Key, offset: i32) -> Option<Self::Msg>;
        fn scroll_controller(model: &mut Self::Model, key: Key) -> Option<&mut liuli::core::time::ScrollPhysics>;
        fn on_pre_scroll(model: &mut Self::Model, scroll_key: Key, delta: i32, phase: liuli::core::focus::ScrollPhase, now: InstantMs) -> (i32, Change);
        fn on_overscroll(model: &mut Self::Model, scroll_key: Key, unconsumed_delta: i32, at_end: bool, phase: liuli::core::focus::ScrollPhase, now: InstantMs) -> Change;
        fn on_scroll_update(model: &mut Self::Model, update: ScrollUpdate, now: InstantMs) -> Change;
        fn next_deadline(model: &Self::Model, now: InstantMs) -> Option<InstantMs>;
        fn on_timer(model: &mut Self::Model, now: InstantMs) -> Change;
        fn page_id(model: &Self::Model) -> u8;
        fn is_tab_key(key: Key) -> bool;
        fn page_restore(model: &Self::Model, page: u8) -> PageRestore;
        fn on_page_committed(model: &mut Self::Model, old_page: u8, saved_focus: Option<Key>, saved_scroll_key: Option<Key>, saved_scroll_y: i32) ;
    }
}
