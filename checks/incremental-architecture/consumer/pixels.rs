use embedded_graphics_core::{
    Pixel, draw_target::DrawTarget, geometry::OriginDimensions, pixelcolor::IntoStorage,
};
use liuli::{core::view::SlotLink, prelude::*};
use panel::{Runtime, SLOT_COUNT, field, slot};
use std::{cell::Cell, convert::Infallible};
mod families;
mod inputs;
include!("presentation.rs");

thread_local! { static BUILDS: Cell<usize> = const { Cell::new(0) }; }
type Ui<'a> = Engine<'a, 'static, Product>;
struct Product;
#[derive(Clone, PartialEq)]
struct Shape {
    mounted: u128,
    multiline: u128,
}

fn key(i: usize) -> Key {
    Key(100 + i as u32)
}
fn shape(m: &Runtime) -> Shape {
    let mut mounted = 0;
    let mut multiline = 0;
    for (i, value) in m.slots.iter().enumerate() {
        if let Some(v) = value {
            mounted |= 1 << i;
            if family(i) == families::Family::Label && v.as_slice().contains(&b'\n') {
                multiline |= 1 << i;
            }
        }
    }
    Shape { mounted, multiline }
}
fn layout(s: &Shape, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
    BUILDS.set(BUILDS.get() + 1);
    let fill = Length::Fill(1);
    out.root(Key(1), Props::new().size(fill, fill), |ui| {
        ui.column(Key(2), Props::new().size(fill, fill), |ui| {
            for i in 0..SLOT_COUNT {
                if s.mounted & (1 << i) == 0 {
                    continue;
                }
                family(i).mount(ui, key(i), s.multiline & (1 << i) != 0)?;
            }
            Ok(())
        })
    })
}
fn emit(m: &Runtime, i: usize, out: &mut dyn Properties) -> Result<(), BuildError> {
    let value = m.slots[i].expect("mounted output");
    let bytes = value.as_slice();
    if cfg!(isolate_indicator) && i == slot::PERCENT {
        out.text(key(i), format_args!("Brightness"))
    } else {
        family(i).emit(out, key(i), bytes)
    }
}
impl App for Product {
    type Model = Runtime;
    type ViewState = Shape;
    type Msg = ();
    fn view(m: &Runtime) -> impl Scene<Shape> {
        property_scene(shape(m), layout, |out| {
            for i in 0..SLOT_COUNT {
                if m.slots[i].is_some() {
                    emit(m, i, out)?;
                }
            }
            Ok(())
        })
    }
    fn update(_: &mut Runtime, _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }
    fn on_action(_: &Runtime, _: UiAction) -> Option<()> {
        None
    }
}

struct Screen {
    w: usize,
    h: usize,
    pixels: Vec<u16>,
}
impl Screen {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            pixels: vec![0; w * h],
        }
    }
}
impl OriginDimensions for Screen {
    fn size(&self) -> Size {
        Size::new(self.w as u32, self.h as u32)
    }
}
impl DrawTarget for Screen {
    type Color = Rgb565;
    type Error = Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        iter: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, c) in iter {
            if (0..self.w as i32).contains(&p.x) && (0..self.h as i32).contains(&p.y) {
                self.pixels[p.y as usize * self.w + p.x as usize] = c.into_storage();
            }
        }
        Ok(())
    }
}
fn resolve(ui: &Ui<'_>) -> Vec<Option<SlotLink>> {
    (0..SLOT_COUNT)
        .map(|i| {
            ui.active_tree()
                .find_slot_by_key(key(i))
                .and_then(SlotLink::from_slot_u16)
        })
        .collect()
}
fn model() -> Runtime {
    let mut m = Runtime::empty();
    m.set(field::TEMP, 230);
    m.set(field::BRIGHTNESS, 60);
    m.mount();
    m
}

fn run(w: usize, h: usize, trace: &str) {
    use std::io::Write;
    let mut capture = std::env::var_os("PIXEL_CAPTURE").map(|dir| {
        let path = std::path::Path::new(&dir).join(format!("{w}x{h}.rgb565"));
        std::io::BufWriter::new(std::fs::File::create(path).unwrap())
    });
    let font = liuli::text::misc_fixed::MEDIUM_6X10;
    let screen = Rect::new(0, 0, w as u32, h as u32);
    let mut store = Storage::new();
    let mut target = Screen::new(w, h);
    let mut band = vec![0; w * 8];
    let mut ui =
        Engine::<Product>::new_in_place(&mut store, model(), font, screen, InstantMs(0)).unwrap();
    ui.set_band_height(8);
    let mut mounted = resolve(&ui);
    let mut oracle = model();
    for (idx, line) in trace.lines().enumerate() {
        let (case, events) = line.split_once(',').unwrap();
        let now = InstantMs(idx as u64);
        let m = ui.try_model_mut().unwrap();
        m.changed_outputs = 0;
        m.structure_changed = false;
        for e in events.split_whitespace() {
            inputs::apply(m, e);
            inputs::apply(&mut oracle, e);
        }
        m.flush();
        oracle.mount();
        assert_eq!(m.slots, oracle.slots);
        let mut changes = m.changed_outputs;
        let structure = m.structure_changed;
        let before = BUILDS.get();
        let mut rollback = false;
        let mut path = "idle";
        if changes != 0 {
            let mut ids = Vec::new();
            while changes != 0 {
                ids.push(changes.trailing_zeros() as usize);
                changes &= changes - 1;
            }
            let mut patched = false;
            if !structure {
                let slots: Vec<_> = ids.iter().map(|&i| mounted[i].unwrap()).collect();
                let publish = |m: &Runtime, out: &mut dyn Properties| {
                    for &i in &ids {
                        emit(m, i, out)?;
                    }
                    Ok(())
                };
                if events == "B70" {
                    let old_list = ui.active_commands().as_slice().to_vec();
                    let tree = ui.active_tree();
                    let old_percent = tree
                        .text_str(tree.node_by_key(key(slot::PERCENT)).unwrap().props.text())
                        .to_owned();
                    assert!(!ui.experiment_patch(
                        &slots,
                        |m, out| {
                            publish(m, out)?;
                            Err(BuildError::InvalidKind)
                        },
                        now
                    ));
                    assert_eq!(ui.active_commands().as_slice(), old_list);
                    let tree = ui.active_tree();
                    assert_eq!(
                        tree.text_str(tree.node_by_key(key(slot::PERCENT)).unwrap().props.text()),
                        old_percent
                    );
                    rollback = true;
                }
                patched = ui.experiment_patch(&slots, publish, now);
            }
            if patched {
                path = "patch";
            } else {
                ui.experiment_full(now).unwrap();
                mounted = resolve(&ui);
                path = "full";
            }
        }
        let calls = BUILDS.get() - before;
        ui.present_sync(&mut target, &mut band).unwrap();
        let mut fresh_store = Storage::new();
        let mut reference =
            Engine::<Product>::new_in_place(&mut fresh_store, oracle.clone(), font, screen, now)
                .unwrap();
        reference.set_band_height(8);
        let mut fresh = Screen::new(w, h);
        reference.present_sync(&mut fresh, &mut band).unwrap();
        assert_eq!(target.pixels, fresh.pixels, "{w}x{h} {case}");
        if let Some(file) = &mut capture {
            for pixel in &target.pixels {
                file.write_all(&pixel.to_le_bytes()).unwrap();
            }
        }
        let digest = target
            .pixels
            .iter()
            .fold(0_u64, |v, &p| v.rotate_left(7) ^ u64::from(p));
        let commands = ui.active_commands().count;
        println!("{w},{h},{case},{events},{path},{calls},{rollback},true,{digest:016x},{commands}");
    }
}

fn main() {
    let trace = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let (_, mut trace) = trace.split_once('\n').unwrap();
    trace = trace.trim_end();
    let trace = format!(
        "{trace}\nhidden_rows,R7\nopen_and_edit,M1 I12 H75 R8\ndiamond,I13 H70 H75\nclose_and_edit,H50 M0 R9\nclosed_rows_again,R10\nvisible_count,N32\nnet_zero,N30 N32"
    );
    println!(
        "width,height,case,events,path,layout_calls,verified_rollback,rgb565_equal,digest,commands"
    );
    run(128, 64, &trace);
    run(800, 480, &trace);
}
