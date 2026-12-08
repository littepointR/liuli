mod count;
use count::Counted;
use liuli::prelude::*;
use liuli_lvgl_widgets::{Model, Page, WidgetsApp};
use liuli_mono_demo::*;
use liuli_sim::session::AppSession;
use liuli_themes::DesignSystem;
use liuli_widget_demo::theme_showcase::*;

trait Observe: App {
    fn message(msg: &Self::Msg) -> String;
    fn state(model: &Self::Model) -> String;
}

impl Observe for WidgetsApp {
    fn message(msg: &Self::Msg) -> String {
        use liuli_lvgl_widgets::Message;
        match msg {
            Message::Action(ev) => format!("Action({ev:?})"),
            Message::Pointer(key, ev) => format!("Pointer({key:?}, {ev:?})"),
        }
    }
    fn state(m: &Model) -> String {
        format!("page={} experience={} name={:?} caret={} birthday={:?} calendar={:?} open={} chart={:?} pan={}",
            m.page_index(), m.experience, m.name.editor.text(), m.name.editor.cursor(),
            m.birthday.value(), m.birthday.calendar().selected, m.birthday.is_open(),
            m.revenue.cursor.sample_index, m.revenue.scroll_x)
    }
}

impl Observe for MonoDemoApp {
    fn message(msg: &Self::Msg) -> String { format!("{msg:?}") }
    fn state(m: &MonoDemoModel) -> String {
        match m.page {
            MonoPage::Ctl => format!("taps={} badge={} toggle={} slider={} ticked={} knob={} progress={} cursor={}",
                m.taps, m.badge_hits, m.toggle_on, m.slider_val, m.ticked_val, m.knob_val, m.progress_val, m.cursor_idx),
            MonoPage::Sel => format!("checked={} radio={} roller={} dropdown={}:{} refreshes={}",
                m.checked, m.radio_idx, m.roller.selected, m.dropdown.open, m.dropdown.selected, m.refreshes),
            MonoPage::Num => format!("sub={} spin={} range={}:{} kelvin={} pin_len={} ip={:?} hex={}",
                m.num_sub, m.spin.value, m.range.low, m.range.high, m.kelvin, m.pin.len(), m.ipv4.octets, m.hex.value),
            MonoPage::Clk => format!("sub={} date={:?} time={:?} duration={} repeat={} selected={:?}",
                m.clk_sub, m.date.date, m.time.time, m.dur.total_seconds, m.repeat.mask.0, m.cal.selected),
            MonoPage::Txt => format!("text={:?} caret={} keyboard={} multi={:?}",
                m.ime_ctrl.editor.text(), m.ime_ctrl.editor.cursor(), m.kbd_open, m.multi.text()),
            MonoPage::Vis => format!("mode={} tick={} table={:?}", m.vis_mode, m.vis_tick, m.table_sel),
            MonoPage::Nav => format!("sub={} row={:?} wizard={} tree={} accordion={} softkey={}",
                m.nav_sub, m.menu.state.selected(), m.wizard_step, m.tree_expanded, m.accordion_open, m.softkey_sel),
        }
    }
}

impl Observe for ThemeShowcaseApp {
    fn message(msg: &Self::Msg) -> String { format!("{msg:?}") }
    fn state(m: &ShowcaseModel) -> String {
        format!("page={:?} slider={} text={:?} caret={} toggle={} chip={} primary={} secondary={}",
            m.page, m.slider_value, m.editor.text(), m.editor.cursor(), m.toggle_on,
            m.chip_checked, m.primary_clicks, m.secondary_clicks)
    }
}

struct Replay<'s, A: Observe> {
    app: AppSession<'s, 'static, Counted<A>>,
    full: AppSession<'s, 'static, Counted<A>>,
    name: &'static str,
    t: u64,
    retained_updates: usize,
}

#[derive(Clone, Copy)]
enum Input<'a> {
    Raw(Option<RawInput>),
    Text(TextInput<'a>),
}
impl Input<'_> {
    fn apply<A: Observe>(self, session: &mut AppSession<'_, 'static, Counted<A>>, now: InstantMs) {
        match self {
            Self::Raw(event) => {
                session.step(now, event, true).unwrap();
            }
            Self::Text(event) => {
                session.text(now, event, true).unwrap();
            }
        }
    }
}

fn hash(words: &[u16]) -> u64 {
    words
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
}

impl<'s, A: Observe> Replay<'s, A> {
    fn new(
        stores: [&'s mut Storage; 2],
        name: &'static str,
        size: Size,
        model: impl Fn() -> A::Model,
        fonts: FontSet<'static>,
    ) -> Self {
        assert!(
            A::ADAPTIVE_LAYOUT && A::OUTPUT_VIEW.is_some(),
            "this replay counts full layout passes for routed, adaptive apps"
        );
        let [a, b] = stores;
        let mut full = AppSession::new(b, model(), fonts, size, InstantMs(0), true).unwrap();
        full.engine_mut().set_full_rebuilds(true);
        Self {
            app: AppSession::new(a, model(), fonts, size, InstantMs(0), true).unwrap(),
            full,
            name,
            t: 0,
            retained_updates: 0,
        }
    }

    fn step(&mut self, event: Option<RawInput>, elapsed: u64) {
        let mut input = String::new();
        if let Some(e) = event {
            liuli::core::trace::format_raw_input(e, &mut input).unwrap();
        } else {
            input.push_str("tick");
        }
        self.frame(&input, elapsed, Input::Raw(event));
    }
    fn text(&mut self, event: TextInput<'_>, label: &str) {
        self.frame(label, 16, Input::Text(event));
    }

    fn frame(&mut self, input: &str, elapsed: u64, event: Input<'_>) {
        self.t += elapsed;
        let tree = self.app.engine().active_tree() as *const _;
        let version = self.app.engine().scene_version();
        count::take();
        event.apply(&mut self.app, InstantMs(self.t));
        let calls = count::take();
        event.apply(&mut self.full, InstantMs(self.t));
        let full_calls = count::take();
        let local = &self.app;
        let full = &self.full;
        let cmd = local.engine().active_commands();
        let fb = local.screen().words();
        let delta = local.engine().scene_version().wrapping_sub(version);
        let same = tree == local.engine().active_tree() as *const _;
        if calls.layout_passes == 0 && delta == 1 {
            self.retained_updates += 1;
        }
        let equal = fb == full.screen().words();
        let same_cmds = cmd.as_slice() == full.engine().active_commands().as_slice();
        let observe = |session: &AppSession<'_, 'static, Counted<A>>| {
            let e = session.engine();
            let mut scroll: Vec<_> = e.active_tree().scroll_slots()
                .map(|(_, n)| (n.key.0, n.scroll_y)).collect();
            scroll.sort_unstable();
            (A::page_id(e.model()), e.focus().focused_key(), scroll, A::state(e.model()))
        };
        let state = observe(local);
        assert_eq!(state, observe(full), "{} at {} {}", self.name, self.t, input);
        assert_eq!(calls.messages, full_calls.messages, "{} at {} {}", self.name, self.t, input);
        let csv = |s: String| format!("\"{}\"", s.replace('"', "\"\""));
        let keys = calls
            .model_paints
            .iter()
            .map(|k| k.0.to_string())
            .collect::<Vec<_>>()
            .join("|");
        println!(
            "{},{},{},{},{},{},{},{:016x},{:016x},{},{},{},{},{},{},{},{},{},{},{}",
            self.name,
            liuli::core::capacity::MAX_ANIMATIONS,
            self.t,
            input,
            delta,
            same,
            cmd.count,
            hash(fb),
            hash(full.screen().words()),
            same_cmds,
            equal,
            calls.layout_passes,
            full_calls.layout_passes,
            keys,
            full_calls.model_paints.len(),
            csv(format!("{:?}", calls.messages)), state.0,
            csv(format!("{:?}", state.1)), csv(format!("{:?}", state.2)), csv(state.3)
        );
        assert!(
            equal && same_cmds,
            "{} at {} {}, raster={} commands={}",
            self.name,
            self.t,
            input,
            equal,
            same_cmds
        );
        if self.name == "mono-controls"
            && self.t == 176
            && liuli::core::capacity::HAS_ANIMATION_TAIL
            && liuli::core::capacity::MAX_PROPERTY_BINDINGS >= 10
        {
            assert!(
                !calls.model_paints.contains(&KEY_CTL_CURSOR),
                "badge transition repainted unchanged cursor"
            );
        }
    }

    fn drag(&mut self, key: Key, positions: &[i32]) {
        let rect = self
            .app
            .engine()
            .active_tree()
            .node_by_key(key)
            .unwrap()
            .visible_rect;
        assert!(
            rect.w >= 8 && rect.h >= 5,
            "{} hidden {key:?} {rect:?}",
            self.name
        );
        let id = PointerId(1);
        let point = |part: i32| {
            Point::new(
                rect.x + (rect.w as i32 - 1) * part / 10,
                rect.y + rect.h as i32 / 2,
            )
        };
        for (i, part) in positions.iter().enumerate() {
            let pos = point(*part);
            let e = if i == 0 {
                RawInput::PointerDown { id, pos }
            } else if i + 1 == positions.len() {
                RawInput::PointerUp { id, pos }
            } else {
                RawInput::PointerMove { id, pos }
            };
            self.step(Some(e), 16);
        }
    }
    fn tap(&mut self, key: Key) {
        self.drag(key, &[5, 5]);
    }
    fn key(&mut self, input: RawInput) {
        self.step(Some(input), 16);
    }
}
fn run<A: Observe>(
    name: &'static str,
    size: Size,
    model: impl Fn() -> A::Model,
    fonts: FontSet<'static>,
    script: impl FnOnce(&mut Replay<'_, A>),
) {
    if std::env::args()
        .nth(1)
        .is_some_and(|filter| !name.starts_with(&filter))
    {
        return;
    }
    let mut a = Box::new(Storage::new());
    let mut b = Box::new(Storage::new());
    let mut replay = Replay::new([&mut a, &mut b], name, size, model, fonts);
    script(&mut replay);
}
fn main() {
    std::thread::Builder::new()
        .stack_size(32 << 20)
        .spawn(traces)
        .unwrap()
        .join()
        .unwrap();
}
fn traces() {
    println!(
        "case,animation_capacity,time_ms,raw_input,scene_commits,same_tree,commands,routed_hash,full_hash,commands_equal,framebuffer_equal,routed_layout_passes,full_layout_passes,routed_model_paint_keys,full_model_paints,messages,page,focus,scroll,model"
    );
    let size = Size::new(800, 900);
    run::<WidgetsApp>(
        "lvgl-profile",
        size,
        || Model::new(size),
        liuli_lvgl_widgets::fonts(),
        |r| {
            r.drag(Key(67), &[3, 4, 5, 7, 7]);
            r.key(RawInput::Adjust(-1));
            assert_ne!(r.app.engine().model().experience, 42);
            assert!(
                r.retained_updates >= 2,
                "experience must retain its page across stable drag samples"
            );
            r.tap(Key(68));
            r.step(None, 320);
        },
    );
    run::<WidgetsApp>(
        "lvgl-edit",
        size,
        || Model::new(size),
        liuli_lvgl_widgets::fonts(),
        |r| {
            r.tap(Key(50));
            r.text(TextInput::Commit("ua"), "kind=text&op=commit&value=ua");
            r.text(TextInput::Left, "kind=text&op=left");
            r.text(TextInput::Backspace, "kind=text&op=backspace");
        },
    );
    run::<WidgetsApp>(
        "lvgl-birthday",
        size,
        || Model::new(size),
        liuli_lvgl_widgets::fonts(),
        |r| {
            r.tap(Key(90));
            r.tap(Key(93));
            r.key(RawInput::Nav(NavDir::Right));
            r.tap(Key(95));
            r.tap(Key(97));
        },
    );
    run::<WidgetsApp>(
        "lvgl-analytics",
        size,
        || {
            let mut m = Model::new(size);
            m.page = Page::Analytics;
            m
        },
        liuli_lvgl_widgets::fonts(),
        |r| {
            r.drag(Key(220), &[4, 5, 7, 8, 8]);
            r.key(RawInput::Nav(NavDir::Right));
            r.step(None, 200);
            r.step(None, 1000);
        },
    );
    let size = Size::new(320, 480);
    for (name, page, sub) in [
        ("mono-controls", MonoPage::Ctl, 0),
        ("mono-selection", MonoPage::Sel, 0),
        ("mono-numbers", MonoPage::Num, 0),
        ("mono-network", MonoPage::Num, 1),
        ("mono-clock", MonoPage::Clk, 0),
        ("mono-calendar", MonoPage::Clk, 1),
        ("mono-text", MonoPage::Txt, 0),
        ("mono-visual", MonoPage::Vis, 0),
        ("mono-table", MonoPage::Vis, 4),
        ("mono-navigation", MonoPage::Nav, 1),
    ] {
        run::<MonoDemoApp>(
            name,
            size,
            || {
                let mut m = MonoDemoModel::for_size(size);
                m.page = page;
                m.num_sub = sub;
                m.clk_sub = sub;
                m.nav_sub = sub;
                m.vis_mode = sub;
                m
            },
            mono_fonts().unwrap(),
            |r| match page {
                MonoPage::Ctl => {
                    r.drag(KEY_CTL_SLIDER, &[2, 4, 5, 8, 8]);
                    r.tap(KEY_CTL_BADGE_BTN);
                    for _ in 0..8 {
                        r.step(None, 32);
                    }
                    r.step(None, 500);
                }
                MonoPage::Sel => {
                    r.tap(KEY_SEL_CHECK);
                    r.tap(KEY_SEL_RADIO_B);
                    r.tap(KEY_SEL_ROLLER);
                    r.key(RawInput::Adjust(1));
                }
                MonoPage::Num if sub == 0 => {
                    r.drag(KEY_NUM_SPIN, &[4, 5, 7, 7]);
                    r.tap(KEY_NUM_SEG);
                    r.key(RawInput::Activate);
                    r.drag(KEY_NUM_RANGE, &[2, 4, 6, 6]);
                }
                MonoPage::Num => {
                    r.tap(KEY_NUM_IPV4);
                    r.tap(KEY_NUM_SEG);
                    r.drag(KEY_NUM_HEX, &[2, 5, 6, 6]);
                    r.tap(KEY_NUM_PIN);
                }
                MonoPage::Clk if sub == 0 => {
                    r.tap(KEY_CLK_SEG);
                    r.drag(KEY_CLK_DATE, &[3, 4, 6, 6]);
                    r.tap(KEY_CLK_REPEAT);
                    r.key(RawInput::Adjust(1));
                }
                MonoPage::Clk => {
                    r.tap(KEY_CLK_CAL);
                    r.key(RawInput::Nav(NavDir::Right));
                    r.key(RawInput::Activate);
                }
                MonoPage::Txt => {
                    r.tap(KEY_TXT_MULTI);
                    r.text(TextInput::Commit("x"), "kind=text&op=commit&value=x");
                    r.text(TextInput::Left, "kind=text&op=left");
                    r.key(RawInput::Activate);
                    r.tap(KEY_TXT_KBD_BTN);
                    r.tap(KEY_TXT_KBD);
                }
                MonoPage::Vis if sub == 4 => {
                    r.tap(Key(VIS_TABLE_BASE + 100));
                    r.tap(Key(VIS_TABLE_BASE + 116));
                    r.tap(Key(VIS_TABLE_BASE + 116));
                }
                MonoPage::Vis => {
                    r.tap(KEY_VIS_PULSE);
                    r.tap(KEY_VIS_MODE);
                    r.tap(KEY_VIS_PULSE);
                }
                MonoPage::Nav => {
                    r.tap(KEY_NAV_WIZARD);
                    r.tap(KEY_NAV_TREE);
                    r.tap(Key(SOFTKEY_BASE + 2));
                    r.tap(KEY_NAV_ACCORDION);
                }
            },
        );
    }
    for (name, system) in [
        ("theme-md1", DesignSystem::Md1),
        ("theme-mono", DesignSystem::Mono),
    ] {
        run::<ThemeShowcaseApp>(
            name,
            size,
            || {
                let mut m = ShowcaseModel::new(size, FontId::Body16);
                m.page = ShowcasePage::Forms;
                m.system = system;
                m
            },
            liuli_lvgl_widgets::fonts(),
            |r| {
                r.drag(KEY_SLIDER, &[3, 4, 5, 7, 7]);
                r.tap(KEY_TEXT_FIELD);
                r.text(TextInput::Commit("a"), "kind=text&op=commit&value=a");
                r.text(TextInput::Left, "kind=text&op=left");
                r.text(TextInput::Compose("q"), "kind=text&op=compose&value=q");
                r.text(TextInput::Cancel, "kind=text&op=cancel");
                r.key(RawInput::Activate);
                r.tap(KEY_TOGGLE);
                r.tap(KEY_CHIP_CHECK);
                r.step(None, 400);
            },
        );
    }
}
