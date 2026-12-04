//! Only the reading changes. The other controls still need their full-frame painters.
use liuli::prelude::*;

pub struct Label;
#[cfg(not(target_os = "none"))]
pub static LAYOUT_CALLS: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
const READING: Source<u32> = Source::new(29);
const DIGITS: Output = text_output!([n = READING], "{n:02}");

impl App for Label {
    type Model = u32;
    type ViewState = ();
    type Msg = ();
    const OUTPUT_VIEW: Option<OutputView<u32, ()>> = Some(OutputView::model(
        |n, source| (source.index() == READING.index()).then(|| SourceValue::scalar(n)),
        |_, values, view| {
            #[cfg(not(target_os = "none"))]
            LAYOUT_CALLS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
            view.root(Key(1), Props::new(), |ui| {
                let mut label = NodeProps::new().size(Length::Px(24), Length::Px(16));
                label.max_lines = 1;
                ui.output(Key(2), label, values, &DIGITS)?;
                ui.toggle(Key(3), NodeProps::new().size(Length::Px(24), Length::Px(8)))?;
                let mut gauge = NodeProps::new().size(Length::Px(24), Length::Px(8));
                gauge.max = 100;
                gauge.value = 50;
                ui.progress_bar(Key(4), gauge)?;
                liuli_widgets::meter(ui, Key(5), 0..=100, 50, liuli_widgets::Theme::DARK)
            })
        },
    ));
    fn custom_view_sources(_model: &Self::Model, _: Key) -> u32 {
        // The static meter paints its own retained properties.
        0
    }
    fn update(n: &mut u32, _: (), _: InstantMs) -> Change {
        *n = (*n + 1) % 100;
        Change::Sources(READING.mask())
    }
    fn on_timer(n: &mut u32, now: InstantMs) -> Change {
        Self::update(n, (), now)
    }
    fn on_action(_: &u32, _: UiAction) -> Option<()> {
        None
    }
}
