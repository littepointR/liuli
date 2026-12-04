use liuli::prelude::*;
use std::cell::Cell;

struct Device {
    status: Status,
    backlight: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Mode {
    Off = 1,
    Heat,
    Cool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Status {
    revision: u32,
    value: u16,
    mode: Mode,
}
impl Status {
    fn new(revision: u32, value: u16, mode: Mode) -> Self {
        Self {
            revision,
            value,
            mode,
        }
    }
}
#[derive(Debug)]
enum Message {
    Group(Status),
    SetReading(Status),
    SetMode(Status),
    EditReading(Mode),
    EditMode(u16),
}
thread_local! { static EMITTED: Cell<[usize; 2]> = const { Cell::new([0; 2]) }; }
fn emitted<T>(slot: usize, value: T) -> T {
    let mut counters = EMITTED.get();
    counters[slot] += 1;
    EMITTED.set(counters);
    value
}
output_sources! {
    struct Fields for Device {
        @start Self::START;
        Reading: [Status] => status @ |s| s.revision,
        Mode: [Status] => r#status @ |s| s.mode as u8,
        Backlight: u8 => backlight,
    }
}
impl Fields {
    const START: u8 = 2;
}
const READING: Output = text_output!([ref s = Fields::Reading.source()], "{}", emitted(0, s.value));
const MODE: Output = text_output!([ref s = Fields::Mode.source()], "{}", emitted(1, s.mode as u8));
struct Panel;
impl App for Panel {
    type Model = Device;
    type Msg = Message;
    type ViewState = ();
    const OUTPUT_VIEW: Option<OutputView<Device, ()>> =
        Some(OutputView::model(Fields::read, |_, values, out| {
            out.root(Key(1), Props::new(), |ui| {
                let label = NodeProps::new()
                    .size(Length::Px(32), Length::Px(16))
                    .max_lines(1);
                ui.output(Key(2), label, values, &READING)?;
                ui.output(Key(3), label, values, &MODE)
            })
        }));
    fn update(model: &mut Device, message: Self::Msg, _: InstantMs) -> Change {
        match message {
            Message::Group(status) => {
                model.status = status;
                Change::Sources(Fields::MASK)
            }
            Message::SetReading(status) => Fields::Reading.set(model, status),
            Message::SetMode(status) => Fields::Mode.set(model, status),
            Message::EditReading(mode) => Fields::Reading.edit(model, |s| {
                let changed = s.mode != mode;
                s.mode = mode;
                changed
            }),
            Message::EditMode(value) => Fields::Mode.edit(model, |s| {
                if s.value == value {
                    return false;
                }
                s.value = value;
                s.revision += 1;
                true
            }),
        }
    }
    fn on_action(_: &Device, _: UiAction) -> Option<Self::Msg> {
        None
    }
}

#[test]
fn every_public_write_evaluates_only_changed_projections_of_the_same_object() {
    let mut store = Box::new(Storage::new());
    let mut ui = Engine::<Panel>::new_in_place(
        &mut store,
        Device {
            status: Status::new(0, 10, Mode::Off),
            backlight: 40,
        },
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 80, 40),
        InstantMs(0),
    )
    .unwrap();
    let start = core::ptr::from_ref(ui.active_tree());
    for (i, (message, expected)) in [
        (Message::Group(Status::new(1, 11, Mode::Off)), [1, 0]),
        (Message::Group(Status::new(1, 11, Mode::Off)), [0, 0]),
        (Message::Group(Status::new(1, 11, Mode::Heat)), [0, 1]),
        (Message::Group(Status::new(2, 12, Mode::Cool)), [1, 1]),
        (Message::SetReading(Status::new(2, 12, Mode::Off)), [0, 1]),
        (Message::SetMode(Status::new(3, 13, Mode::Off)), [1, 0]),
        (Message::SetReading(Status::new(3, 13, Mode::Off)), [0, 0]),
        (Message::EditReading(Mode::Cool), [0, 1]),
        (Message::EditMode(14), [1, 0]),
        (Message::EditMode(14), [0, 0]),
    ]
    .into_iter()
    .enumerate()
    {
        EMITTED.set([0, 0]);
        ui.try_message(message, InstantMs(1 + i as u64), false)
            .unwrap();
        assert_eq!(EMITTED.get(), expected);
        assert!(core::ptr::eq(start, ui.active_tree()));
    }
    let tree = ui.active_tree();
    assert_eq!(
        tree.text_str(tree.node_by_key(Key(2)).unwrap().props.text()),
        "14"
    );
    assert_eq!(
        tree.text_str(tree.node_by_key(Key(3)).unwrap().props.text()),
        "3"
    );
}

#[test]
fn edits_publish_only_projections_of_the_written_member() {
    let mut device = Device {
        status: Status::new(0, 10, Mode::Off),
        backlight: 40,
    };
    let status = Fields::Reading.source().mask() | Fields::Mode.source().mask();
    assert_eq!(
        Fields::Mode.set(&mut device, Status::new(1, 11, Mode::Off)),
        Change::Sources(status)
    );
    assert_eq!(
        Fields::Backlight.set(&mut device, 50),
        Change::Sources(Fields::Backlight.source().mask())
    );
}
