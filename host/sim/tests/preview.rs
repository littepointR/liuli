use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use liuli_sim::preview::PreviewServer;

fn http_request(addr: SocketAddr, request: &str) -> (String, Vec<u8>) {
    let mut last_err = None;
    let mut stream = None;
    for _ in 0..20 {
        match TcpStream::connect(addr) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => {
                last_err = Some(e);
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
    let mut stream = stream.unwrap_or_else(|| panic!("failed to connect {addr}: {last_err:?}"));
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    stream.flush().unwrap();

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();

    let split_pos = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("missing HTTP header terminator");
    let header = String::from_utf8_lossy(&raw[..split_pos]).into_owned();
    let body = raw[split_pos + 4..].to_vec();
    (header, body)
}

fn post_form(addr: SocketAddr, path: &str, body: &str) -> (String, String) {
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let (hdr, raw) = http_request(addr, &req);
    (hdr, String::from_utf8(raw).expect("valid utf8 body"))
}

fn extract_json_u64(json: &str, key: &str) -> u64 {
    let start = json
        .find(key)
        .unwrap_or_else(|| panic!("missing key '{key}' in {json}"))
        + key.len();
    let digits: String = json[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits
        .parse()
        .unwrap_or_else(|e| panic!("invalid u64 for '{key}' in {json}: {e}"))
}

#[test]
fn file_watcher_detects_modifications() {
    use liuli_sim::preview::FileWatcher;
    let unique = format!(
        "liuli_watch_test_{}_{}.txt",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let path = std::env::temp_dir().join(unique);
    std::fs::write(&path, b"v1").expect("create watched file");

    let mut watcher = FileWatcher::new(vec![path.clone()]);
    assert_eq!(watcher.watched_count(), 1);
    assert_eq!(watcher.revision(), 0);
    assert!(!watcher.poll());

    std::fs::write(&path, b"version-2").expect("modify watched file");
    assert!(watcher.poll());
    assert_eq!(watcher.revision(), 1);
    assert_eq!(watcher.status_json(), "{\"revision\":1,\"watched\":1}");
    assert!(!watcher.poll());

    let _ = std::fs::remove_file(&path);
}

#[test]
fn clock_controller_accumulates_sub_millisecond_samples() {
    use liuli::prelude::InstantMs;
    use liuli_sim::clock::ClockController;

    let t0 = std::time::Instant::now();
    let mut clk = ClockController::new(InstantMs(100), t0);
    // 500 us leaves 0ms virtual progress first, then accumulates to +1ms on the second 500 us.
    assert_eq!(
        clk.sample_wall(t0 + Duration::from_micros(500)),
        InstantMs(100)
    );
    assert_eq!(
        clk.sample_wall(t0 + Duration::from_micros(1000)),
        InstantMs(101)
    );
    clk.pause(t0 + Duration::from_micros(1500));
    assert_eq!(
        clk.sample_wall(t0 + Duration::from_millis(5)),
        InstantMs(101)
    );
}

#[test]
fn preview_inspect_respects_modeless_overlay_z_order_projection_and_idle_tick_trace() {
    use liuli::prelude::*;
    use liuli::scene::{Scene, layout};
    use liuli::text::misc_fixed::MEDIUM_6X10;
    use liuli_sim::session::AppSession;

    struct InspectApp;
    impl App for InspectApp {
        type Model = ();
        type ViewState = ();
        type Msg = ();
        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn view(_: &()) -> impl Scene {
            layout(
                Key(1),
                Props::new().size(Length::Px(120), Length::Px(80)),
                |root| {
                    root.stack(
                        Key(2),
                        NodeProps::new().size(Length::Px(40), Length::Px(40)),
                        |s| {
                            s.button(
                                Key(10),
                                Props::new()
                                    .input(liuli::core::input::InputSpec::READ_ONLY)
                                    .size(Length::Px(40), Length::Px(40)),
                            )?;
                            s.button(
                                Key(11),
                                Props::new()
                                    .input(liuli::core::input::InputSpec::READ_ONLY)
                                    .size(Length::Px(40), Length::Px(40)),
                            )?;
                            Ok(())
                        },
                    )?;
                    root.set_z_index(Key(10), 5)?;
                    root.set_z_index(Key(11), 1)?;
                    root.button(
                        Key(12),
                        Props::new()
                            .input(liuli::core::input::InputSpec::READ_ONLY)
                            .size(Length::Px(40), Length::Px(40))
                            .focusable(true),
                    )?;
                    root.set_offset(Key(12), 40, 0)?;
                    root.decorate(
                        Key(12),
                        SurfaceStyle::FLAT.with_layer(Layer::OPAQUE.with_scale_permille(500)),
                    )?;
                    root.overlay(
                        Key(30),
                        OverlayPolicy::Modeless,
                        NodeProps::new().size(Length::Px(10), Length::Px(10)),
                        |ov| {
                            ov.button(
                                Key(32),
                                Props::new()
                                    .size(Length::Px(10), Length::Px(10))
                                    .input(liuli::core::input::InputSpec::TRIGGER),
                            )
                        },
                    )?;
                    root.set_offset(Key(30), 80, 0)?;
                    root.set_z_index(Key(30), 20)?;
                    root.overlay(
                        Key(20),
                        OverlayPolicy::Modeless,
                        NodeProps::new().size(Length::Px(40), Length::Px(40)),
                        |ov| {
                            ov.button(
                                Key(22),
                                Props::new()
                                    .size(Length::Px(40), Length::Px(40))
                                    .input(liuli::core::input::InputSpec::TRIGGER),
                            )
                        },
                    )?;
                    root.set_offset(Key(20), 80, 0)
                },
            )
        }
        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
    }

    let server = PreviewServer::bind(0).expect("bind inspect preview server");
    let addr = server.addr();
    let stop = server.stop_handle();
    let handle = thread::spawn(move || {
        let mut storage = Box::new(Storage::new());
        let mut session = AppSession::<InspectApp>::new(
            &mut storage,
            (),
            FontSet::single(MEDIUM_6X10),
            Size::new(120, 80),
            InstantMs(0),
            false,
        )
        .unwrap();
        server.serve_app(&mut session).unwrap();
    });
    thread::sleep(Duration::from_millis(25));

    // 1. Z-order: higher z_index sibling Key(10) wins over later sibling Key(11) at (20, 20).
    let (h1, b1) = http_request(
        addr,
        &format!("GET /inspect?x=20&y=20 HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
    );
    assert!(h1.starts_with("HTTP/1.1 200 OK"), "{h1}");
    let s1 = String::from_utf8(b1).unwrap();
    assert!(s1.contains("focus=("), "missing focus summary: {s1}");
    assert!(
        s1.contains("key=10 Button"),
        "expected higher-z sibling Key(10), got:\n{s1}"
    );

    // 2. Unblocked modeless overlay button Key(22) at (90, 15) wins both input_target & pick_visible.
    let (h2, b2) = http_request(
        addr,
        &format!("GET /inspect?x=90&y=15 HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
    );
    assert!(h2.starts_with("HTTP/1.1 200 OK"), "{h2}");
    let s2 = String::from_utf8(b2).unwrap();
    assert!(
        s2.contains("input_target=Some(Key(22))"),
        "expected modeless overlay target Key(22), got:\n{s2}"
    );
    assert!(
        s2.contains("key=22 Button"),
        "expected modeless overlay visual Key(22), got:\n{s2}"
    );
    // Earlier-declared higher-z modeless overlay Key(30)/Key(32) wins over later Key(20)/Key(22) at (85, 5).
    let (hz, bz) = http_request(
        addr,
        &format!("GET /inspect?x=85&y=5 HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
    );
    assert!(hz.starts_with("HTTP/1.1 200 OK"), "{hz}");
    let sz_str = String::from_utf8(bz).unwrap();
    assert!(
        sz_str.contains("key=32 Button") && sz_str.contains("input_target=Some(Key(32))"),
        "expected higher-z earlier overlay Key(32), got:\n{sz_str}"
    );

    // 3. Scaled 2D layer at (60, 20) reports projected bounds (50% of 40x40 centered at (60, 20) -> 20x20).
    let (h3, b3) = http_request(
        addr,
        &format!("GET /inspect?x=60&y=20 HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
    );
    assert!(h3.starts_with("HTTP/1.1 200 OK"), "{h3}");
    let s3 = String::from_utf8(b3).unwrap();
    assert!(
        s3.contains("projected=Rect { x: 50, y: 10, w: 20, h: 20 }"),
        "expected scaled projected rect for Key(12), got:\n{s3}"
    );

    // 4. Idle /tick calls with no frame advance must not bloat /trace.
    let (_, tr0) = http_request(
        addr,
        &format!("GET /trace HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
    );
    let tr0_str = String::from_utf8(tr0).unwrap();
    for _ in 0..3 {
        let (ht, _) = http_request(
            addr,
            &format!(
                "POST /tick HTTP/1.1\r\nHost: {addr}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            ),
        );
        assert!(ht.starts_with("HTTP/1.1 200 OK"), "{ht}");
    }
    let (_, tr1) = http_request(
        addr,
        &format!("GET /trace HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
    );
    let tr1_str = String::from_utf8(tr1).unwrap();
    assert_eq!(tr0_str, tr1_str, "idle ticks must not append trace lines");

    stop.store(true, Ordering::Relaxed);
    handle.join().expect("inspect preview server exits cleanly");
}

#[test]
fn preview_composition_press_preserves_its_editor_and_trace_order() {
    use liuli::prelude::*;
    use liuli::text::misc_fixed::MEDIUM_6X10;
    use liuli_sim::session::AppSession;

    struct Editors;
    impl App for Editors {
        type Model = Vec<(Key, String)>;
        type ViewState = ();
        type Msg = ();
        fn update(_: &mut Self::Model, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn view(_: &Self::Model) -> impl Scene {
            layout(Key(1), Props::new(), |root| {
                root.row(Key(4), NodeProps::new(), |row| {
                    for key in [Key(2), Key(3)] {
                        row.custom(
                            key,
                            NodeProps::new()
                                .size(Length::Px(8), Length::Px(8))
                                .focusable(true)
                                .clickable(true),
                        )?;
                    }
                    Ok(())
                })
            })
        }
        fn on_action(_: &Self::Model, _: UiAction) -> Option<()> {
            None
        }
        fn accepts_text(_: &Self::Model, key: Key) -> bool {
            matches!(key, Key(2) | Key(3))
        }
        fn update_text(
            model: &mut Self::Model,
            key: Key,
            text: TextInput<'_>,
            _: InstantMs,
        ) -> Option<Change> {
            model.push((key, format!("{text:?}")));
            Some(Change::Unchanged)
        }
    }

    let server = PreviewServer::bind(0).unwrap();
    let addr = server.addr();
    let stop = server.stop_handle();
    let handle = thread::spawn(move || {
        let mut storage = Box::new(Storage::new());
        let mut app = AppSession::<Editors>::new(
            &mut storage,
            vec![],
            FontSet::single(MEDIUM_6X10),
            Size::new(24, 12),
            InstantMs(0),
            true,
        )
        .unwrap();
        server.serve_app(&mut app).unwrap();
        app.engine().model().clone()
    });
    let post = |path, body| {
        let (header, data) = post_form(addr, path, body);
        assert!(header.starts_with("HTTP/1.1 200"), "{header} {data}");
    };
    let down_a = "kind=down&v=1&x=3&y=3";
    let up_a = "kind=up&v=1&x=3&y=3";
    let down_b = "kind=down&v=1&x=11&y=3";
    post("/input", down_a);
    post("/input", up_a);
    post("/text?op=compose&owner=2", "first");
    post("/input?owner=2", down_a);
    post("/input", up_a);
    post("/text?op=compose&owner=2", "second");
    post("/input?owner=2", down_b);
    post("/input", "kind=up&v=1&x=11&y=3");
    post("/text?op=commit&owner=2", "stale");
    post("/text?op=commit&owner=3", "local");
    let (_, bytes) = http_request(
        addr,
        &format!("GET /trace HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
    );
    stop.store(true, Ordering::Relaxed);
    assert_eq!(
        handle.join().unwrap(),
        [
            (Key(2), "Compose(\"first\")".into()),
            (Key(2), "Cancel".into()),
            (Key(2), "Compose(\"second\")".into()),
            (Key(2), "Cancel".into()),
            (Key(3), "Commit(\"local\")".into()),
        ]
    );
    let trace = String::from_utf8(bytes).unwrap();
    let events: Vec<_> = trace
        .lines()
        .skip(1)
        .map(|s| s.split_once(' ').unwrap().1)
        .filter(|e| *e != "tick")
        .collect();
    assert_eq!(
        events,
        [
            down_a,
            up_a,
            "text compose 6669727374",
            "composition press-first 1 3 3",
            up_a,
            "text compose 7365636f6e64",
            "composition cancel-first 1 11 3",
            "kind=up&v=1&x=11&y=3",
            "text commit 6c6f63616c"
        ]
    );
}

#[test]
fn preview_records_delivered_text_through_paint_failure_and_replays_the_frame() {
    use liuli::prelude::*;
    use liuli::text::misc_fixed::MEDIUM_6X10;
    use liuli_sim::{
        session::AppSession,
        trace::{OwnedTextOp, replay_trace},
    };
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8},
    };

    #[derive(Default)]
    struct Model {
        value: String,
        activations: usize,
        suspend_editor: bool,
        preedit: String,
        received: Vec<OwnedTextOp>,
        fail_paint: Arc<AtomicBool>,
        timer_mode: Arc<AtomicU8>,
    }
    struct Editor;
    impl App for Editor {
        type Model = Model;
        type ViewState = ();
        type Msg = ();
        fn view(m: &Model) -> impl Scene {
            layout(Key(1), Props::new(), |ui| {
                ui.row(Key(5), NodeProps::new(), |row| {
                    for key in [Key(2), Key(3)] {
                        row.button(
                            key,
                            Props::new()
                                .size(Length::Px(18), Length::Px(12))
                                .focusable(true)
                                .clickable(true),
                        )?;
                    }
                    Ok(())
                })?;
                ui.custom(
                    Key(4),
                    NodeProps::new().size(Length::Px(48), Length::Px(12)),
                )?;
                ui.set_custom_rev(
                    Key(4),
                    ((m.received.len() + m.activations) * 2) as u32 + u32::from(m.suspend_editor),
                )
            })
        }
        fn on_action(_: &Model, action: UiAction) -> Option<()> {
            matches!(action.kind, ActionKind::Activate).then_some(())
        }
        fn update(m: &mut Model, _: (), _: InstantMs) -> Change {
            m.activations += 1;
            Change::View
        }
        fn accepts_text(m: &Model, key: Key) -> bool {
            key == Key(2) && !m.suspend_editor
        }
        fn on_timer(m: &mut Model, _: InstantMs) -> Change {
            let mode = m.timer_mode.swap(0, Ordering::Relaxed);
            if mode != 0 {
                m.suspend_editor = !m.suspend_editor;
            }
            if mode == 1 {
                Change::View
            } else {
                Change::Unchanged
            }
        }
        fn update_text(m: &mut Model, _: Key, op: TextInput<'_>, _: InstantMs) -> Option<Change> {
            m.received.push(OwnedTextOp::from_input(op));
            match op {
                TextInput::Compose(s) => m.preedit = s.into(),
                TextInput::Commit(s) => {
                    m.value.push_str(s);
                    m.preedit.clear();
                }
                TextInput::Cancel => m.preedit.clear(),
                _ => {}
            }
            Some(Change::View)
        }
        fn paint_model(
            m: &Model,
            key: Key,
            _: &StoredProps,
            c: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if key == Key(4) {
                if m.fail_paint.load(Ordering::Relaxed) {
                    return Err(BuildError::InvalidRange);
                }
                let text = if m.preedit.is_empty() {
                    &m.value
                } else {
                    &m.preedit
                };
                c.text(
                    Rect::new(0, 0, 48, 12),
                    text,
                    Rgb565::new(31, 63, 31),
                    FontId(0),
                    TextAlign::Start,
                )?;
            }
            Ok(())
        }
    }
    let size = Size::new(48, 24);
    let server = PreviewServer::bind(0).unwrap();
    let addr = server.addr();
    let stop = server.stop_handle();
    let model = Model::default();
    let fail_paint = model.fail_paint.clone();
    let timer_mode = model.timer_mode.clone();
    let handle = thread::spawn(move || {
        let mut storage = Box::new(Storage::new());
        let mut app = AppSession::<Editor>::new(
            &mut storage,
            model,
            FontSet::single(MEDIUM_6X10),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        server.serve_app(&mut app).unwrap();
        let m = app.engine().model();
        (
            m.received.clone(),
            m.value.clone(),
            m.activations,
            app.screen().words().to_vec(),
        )
    });
    let post = |path: &str, body: &str, status: &str| {
        let (head, data) = post_form(addr, path, body);
        assert!(head.starts_with(status), "{path}: {head} {data}");
    };
    let get = |path| {
        http_request(
            addr,
            &format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
        )
        .1
    };
    let ok = "HTTP/1.1 200";
    let bad = "HTTP/1.1 400";
    post("/input", "kind=down&v=1&x=23&y=3", ok);
    post("/input", "kind=up&v=1&x=23&y=3", ok);
    post("/text?op=commit", "no editor", bad);
    post("/input", "kind=down&v=1&x=3&y=3", ok);
    post("/input", "kind=up&v=1&x=3&y=3", ok);
    post("/text?op=commit&owner=3", "stale", ok);
    let trace_tail = || {
        String::from_utf8(get("/trace"))
            .unwrap()
            .lines()
            .last()
            .unwrap()
            .split_once(' ')
            .unwrap()
            .1
            .to_owned()
    };
    assert!(
        String::from_utf8(get("/state"))
            .unwrap()
            .contains("\"focus\":2")
    );
    // Revoking a text target can leave the visible view unchanged.
    timer_mode.store(2, Ordering::Relaxed);
    post("/text?op=commit&owner=2", "owner left during advance", ok);
    assert_eq!(trace_tail(), "tick");
    timer_mode.store(1, Ordering::Relaxed);
    post("/tick", "", ok);
    for (path, body) in [
        ("/text?op=commit&owner=2", "rejected before delivery"),
        ("/input", "kind=activate"),
    ] {
        timer_mode.store(1, Ordering::Relaxed);
        fail_paint.store(true, Ordering::Relaxed);
        post(path, body, bad);
        assert_eq!(trace_tail(), "tick", "only the timer ran for {path}");
        fail_paint.store(false, Ordering::Relaxed);
        timer_mode.store(1, Ordering::Relaxed);
        post("/tick", "", ok);
    }
    // An accepted button activation can also precede a paint failure.
    fail_paint.store(true, Ordering::Relaxed);
    post("/input", "kind=activate", bad);
    assert_eq!(trace_tail(), "kind=activate");
    let before_rejected = get("/trace");
    post("/input", "kind=down&v=1&x=23&y=3", bad);
    assert_eq!(get("/trace"), before_rejected);
    fail_paint.store(false, Ordering::Relaxed);
    post("/tick", "", ok);
    for (op, value) in [
        ("compose", "a中"),
        ("cancel", ""),
        ("compose", "b輸"),
        ("commit", "é🙂"),
    ] {
        let before = get("/frame.png");
        fail_paint.store(true, Ordering::Relaxed);
        post(&format!("/text?op={op}&owner=2"), value, bad);
        post("/tick", "", bad);
        assert_eq!(get("/frame.png"), before);
        fail_paint.store(false, Ordering::Relaxed);
        post("/tick", "", ok);
        assert_ne!(get("/frame.png"), before, "recover {op}");
    }
    let trace = String::from_utf8(get("/trace")).unwrap();
    stop.store(true, Ordering::Relaxed);
    let (received, value, activations, pixels) = handle.join().unwrap();
    let expected = [
        OwnedTextOp::Compose("a中".into()),
        OwnedTextOp::Cancel,
        OwnedTextOp::Compose("b輸".into()),
        OwnedTextOp::Commit("é🙂".into()),
    ];
    assert_eq!(received, expected);
    assert_eq!(value, "é🙂");
    let mut storage = Box::new(Storage::new());
    let mut replay = AppSession::<Editor>::new(
        &mut storage,
        Model::default(),
        FontSet::single(MEDIUM_6X10),
        size,
        InstantMs(0),
        true,
    )
    .unwrap();
    replay_trace(&mut replay, &trace).unwrap();
    assert_eq!(replay.engine().model().received, expected);
    assert_eq!(replay.engine().model().value, value);
    assert_eq!(replay.engine().model().activations, activations);
    assert_eq!(replay.screen().words(), pixels);
}

#[test]
fn preview_finishes_the_original_composition_across_failed_pointer_transitions() {
    use liuli::prelude::*;
    use liuli::text::misc_fixed::MEDIUM_6X10;
    use liuli_sim::{session::AppSession, trace::replay_trace};
    use std::sync::{Arc, atomic::AtomicU8};

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Event {
        Press(Key, bool),
        Compose(Key),
        Cancel(Key),
        Commit(Key),
    }
    use Event::*;
    #[derive(Default)]
    struct Model {
        events: Vec<Event>,
        preedit: bool,
        revoked: bool,
        fault: Arc<AtomicU8>,
    }
    const ONCE: u8 = 1;
    const PERSISTENT: u8 = 2;
    const BEFORE_INPUT: u8 = 3;
    const REVOKE: u8 = 4;
    const A: Key = Key(2);
    const B: Key = Key(3);
    struct Editors;
    impl App for Editors {
        type Model = Model;
        type ViewState = ();
        type Msg = Event;
        fn view(m: &Model) -> impl Scene {
            let color = match m.events.last() {
                Some(Press(B, false)) => Rgb565::new(31, 0, 31),
                Some(Cancel(A)) => Rgb565::new(0, 63, 31),
                Some(Commit(B)) => Rgb565::new(0, 63, 0),
                _ if m.preedit => Rgb565::new(31, 0, 0),
                _ => Rgb565::new(0, 0, 0),
            };
            layout(Key(1), Props::new().bg(color), |root| {
                let fault = m.fault.load(Ordering::Relaxed);
                if fault == ONCE {
                    m.fault.store(0, Ordering::Relaxed);
                }
                if matches!(fault, ONCE | PERSISTENT | BEFORE_INPUT) {
                    return Err(BuildError::InvalidRange);
                }
                root.row(Key(4), NodeProps::new(), |row| {
                    for key in [A, B] {
                        row.custom(
                            key,
                            NodeProps::new()
                                .size(Length::Px(8), Length::Px(8))
                                .focusable(true)
                                .clickable(true)
                                .pointer_capture(PointerCaptureMode::Free),
                        )?;
                    }
                    Ok(())
                })
            })
        }
        fn accepts_text(m: &Model, key: Key) -> bool {
            key == B || (key == A && !m.revoked)
        }
        fn on_action(_: &Model, _: UiAction) -> Option<Event> {
            None
        }
        fn on_pointer(m: &Model, key: Key, ev: PointerEvent) -> Option<Event> {
            (ev.phase == PointerPhase::Down).then_some(Press(key, m.preedit))
        }
        fn on_text(_: &Model, key: Key, op: TextInput<'_>) -> Option<Event> {
            Some(match op {
                TextInput::Compose("输入") => Compose(key),
                TextInput::Cancel => Cancel(key),
                TextInput::Commit("é🙂") => Commit(key),
                _ => return None,
            })
        }
        fn update(m: &mut Model, event: Event, _: InstantMs) -> Change {
            match event {
                Compose(_) => m.preedit = true,
                Cancel(_) | Commit(_) => m.preedit = false,
                Press(_, _) => {}
            }
            m.events.push(event);
            Change::View
        }
        fn on_timer(m: &mut Model, _: InstantMs) -> Change {
            match m.fault.load(Ordering::Relaxed) {
                BEFORE_INPUT => Change::View,
                REVOKE => {
                    m.revoked = true;
                    Change::Unchanged
                }
                _ => Change::Unchanged,
            }
        }
    }
    const DOWN_A: &str = "kind=down&v=1&x=3&y=3";
    const DOWN_B: &str = "kind=down&v=1&x=11&y=3";
    const UP_A: &str = "kind=up&v=1&x=3&y=3";
    const UP_B: &str = "kind=up&v=1&x=11&y=3";
    let size = Size::new(24, 12);
    for (target, fault, revoke, expected_suffix) in [
        (DOWN_A, 0, false, vec![Press(A, true), Cancel(A)]),
        (DOWN_A, ONCE, false, vec![Press(A, true), Cancel(A)]),
        (DOWN_A, PERSISTENT, false, vec![Press(A, true), Cancel(A)]),
        (DOWN_B, 0, false, vec![Cancel(A), Press(B, false)]),
        (DOWN_B, ONCE, false, vec![Cancel(A), Press(B, false)]),
        (DOWN_B, PERSISTENT, false, vec![Cancel(A)]),
        (DOWN_A, BEFORE_INPUT, false, vec![Cancel(A)]),
        (DOWN_B, BEFORE_INPUT, false, vec![Cancel(A)]),
        ("blur", BEFORE_INPUT, false, vec![Cancel(A)]),
        (DOWN_B, BEFORE_INPUT, true, vec![Press(B, true), Commit(B)]),
    ] {
        let server = PreviewServer::bind(0).unwrap();
        let addr = server.addr();
        let stop = server.stop_handle();
        let model = Model::default();
        let control = model.fault.clone();
        let handle = thread::spawn(move || {
            let mut storage = Box::new(Storage::new());
            let mut app = AppSession::<Editors>::new(
                &mut storage,
                model,
                FontSet::single(MEDIUM_6X10),
                size,
                InstantMs(0),
                true,
            )
            .unwrap();
            server.serve_app(&mut app).unwrap();
            (
                app.engine().model().events.clone(),
                app.screen().words().to_vec(),
            )
        });
        let post = |path, body, success| {
            let (header, message) = post_form(addr, path, body);
            let status = if success {
                "HTTP/1.1 200"
            } else {
                "HTTP/1.1 400"
            };
            assert!(
                header.starts_with(status),
                "{target} {fault} {path} {header} {message}"
            );
        };
        let get = |path| {
            http_request(
                addr,
                &format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
            )
            .1
        };
        post("/input", DOWN_A, true);
        post("/input", UP_A, true);
        post("/text?op=compose&owner=2", "输入", true);
        let before = get("/frame.png");
        control.store(fault, Ordering::Relaxed);
        if target == "blur" {
            post("/text?op=cancel&owner=2", "", false);
        } else {
            post("/input?owner=2", target, fault == 0);
        }
        if fault == PERSISTENT || fault == BEFORE_INPUT {
            post("/tick", "", false);
            assert_eq!(get("/frame.png"), before);
        }
        control.store(if revoke { REVOKE } else { 0 }, Ordering::Relaxed);
        post("/tick", "", true);
        post("/tick", "", true);
        if target != "blur" {
            post("/input", if target == DOWN_A { UP_A } else { UP_B }, true);
        }
        if revoke {
            post("/input", DOWN_B, true);
            post("/input", UP_B, true);
            post("/text?op=commit&owner=3", "é🙂", true);
        }
        let trace = String::from_utf8(get("/trace")).unwrap();
        stop.store(true, Ordering::Relaxed);
        let (events, pixels) = handle.join().unwrap();
        let expected = [vec![Press(A, false), Compose(A)], expected_suffix].concat();
        assert_eq!(events, expected, "{target} {fault}\n{trace}");
        let mut storage = Box::new(Storage::new());
        let mut replay = AppSession::<Editors>::new(
            &mut storage,
            Model::default(),
            FontSet::single(MEDIUM_6X10),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        replay_trace(&mut replay, &trace).unwrap();
        assert_eq!(
            replay.engine().model().events,
            expected,
            "{target} {fault}\n{trace}"
        );
        assert_eq!(replay.screen().words(), pixels, "{target} {fault}\n{trace}");
    }
}

#[test]
fn composition_press_routes_after_a_single_timer_sample_and_replays_the_pixels() {
    use liuli::prelude::*;
    use liuli::text::misc_fixed::MEDIUM_6X10;
    use liuli_sim::{session::AppSession, trace::replay_trace};

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Layout {
        Fixed,
        Swap,
        Remove,
        Scroll,
    }
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Event {
        Press(Key, bool),
        Compose,
        Cancel,
    }
    use Event::*;
    const A: Key = Key(2);
    const B: Key = Key(3);
    const LIST: Key = Key(4);
    struct Model {
        layout: Layout,
        armed: bool,
        changed: bool,
        preedit: bool,
        timer_samples: usize,
        events: Vec<Event>,
        scroll: ScrollPhysics,
    }
    impl Model {
        fn new(layout: Layout) -> Self {
            Self {
                layout,
                armed: false,
                changed: false,
                preedit: false,
                timer_samples: 0,
                events: Vec::new(),
                scroll: ScrollPhysics::ZERO,
            }
        }
    }
    struct Editors;
    impl App for Editors {
        type Model = Model;
        type ViewState = ();
        type Msg = Event;
        const NESTED_SCROLL: bool = true;
        fn view(m: &Model) -> impl Scene {
            let color = match m.events.last() {
                Some(Press(B, false)) => Rgb565::new(31, 0, 31),
                Some(Cancel) => Rgb565::new(0, 63, 31),
                _ if m.preedit => Rgb565::new(31, 0, 0),
                _ => Rgb565::new(0, 0, 0),
            };
            layout(Key(1), Props::new().bg(color), |root| {
                let children = |ui: &mut Children<'_, '_>| {
                    let order = if m.changed && m.layout == Layout::Swap {
                        [B, A]
                    } else {
                        [A, B]
                    };
                    for key in order {
                        if m.changed && m.layout == Layout::Remove && key == A {
                            continue;
                        }
                        ui.custom(
                            key,
                            NodeProps::new()
                                .size(Length::Px(12), Length::Px(12))
                                .focusable(true)
                                .clickable(true)
                                .pointer_capture(PointerCaptureMode::Free),
                        )?;
                    }
                    Ok(())
                };
                if m.layout == Layout::Scroll {
                    root.scroll_y(
                        LIST,
                        NodeProps::new().size(Length::Px(24), Length::Px(12)),
                        children,
                    )
                } else {
                    root.row(LIST, NodeProps::new(), children)
                }
            })
        }
        fn scroll_controller(m: &mut Model, key: Key) -> Option<&mut ScrollPhysics> {
            (m.layout == Layout::Scroll && key == LIST).then_some(&mut m.scroll)
        }
        fn on_timer(m: &mut Model, _: InstantMs) -> Change {
            m.timer_samples += 1;
            if !std::mem::take(&mut m.armed) || m.layout == Layout::Fixed {
                return Change::Unchanged;
            }
            m.changed = true;
            if m.layout == Layout::Scroll {
                m.scroll.set_offset(12);
            }
            Change::View
        }
        fn accepts_text(_: &Model, key: Key) -> bool {
            matches!(key, A | B)
        }
        fn on_action(_: &Model, _: UiAction) -> Option<Event> {
            None
        }
        fn on_pointer(m: &Model, k: Key, e: PointerEvent) -> Option<Event> {
            (e.phase == PointerPhase::Down).then_some(Press(k, m.preedit))
        }
        fn on_text(_: &Model, key: Key, e: TextInput<'_>) -> Option<Event> {
            assert_eq!(key, A);
            match e {
                TextInput::Compose("输入") => Some(Compose),
                TextInput::Cancel => Some(Cancel),
                _ => None,
            }
        }
        fn update(m: &mut Model, e: Event, _: InstantMs) -> Change {
            match e {
                Compose => {
                    m.armed = true;
                    m.preedit = true;
                }
                Cancel => m.preedit = false,
                Press(..) => {}
            }
            m.events.push(e);
            Change::View
        }
    }
    let size = Size::new(32, 18);
    for (layout, x, marked_owner, suffix) in [
        (Layout::Swap, 4, A, vec![Cancel, Press(B, false)]),
        (Layout::Swap, 16, A, vec![Press(A, true), Cancel]),
        (Layout::Fixed, 4, A, vec![Press(A, true), Cancel]),
        (Layout::Fixed, 16, A, vec![Cancel, Press(B, false)]),
        (Layout::Fixed, 16, B, vec![Press(B, true)]),
        (Layout::Remove, 4, A, vec![Press(B, true)]),
        (Layout::Scroll, 4, A, vec![Cancel, Press(B, false)]),
    ] {
        let mut reference = None;
        for prior_tick in [true, false] {
            let server = PreviewServer::bind(0).unwrap();
            let addr = server.addr();
            let stop = server.stop_handle();
            let handle = thread::spawn(move || {
                let mut store = Box::new(Storage::new());
                let mut app = AppSession::<Editors>::new(
                    &mut store,
                    Model::new(layout),
                    FontSet::single(MEDIUM_6X10),
                    size,
                    InstantMs(0),
                    true,
                )
                .unwrap();
                server.serve_app(&mut app).unwrap();
                let m = app.engine().model();
                (
                    m.events.clone(),
                    m.timer_samples,
                    app.screen().words().to_vec(),
                )
            });
            let post = |path: &str, body: &str| {
                let (h, b) = post_form(addr, path, body);
                assert!(h.starts_with("HTTP/1.1 200"), "{path} {h} {b}")
            };
            post("/input", "kind=down&v=1&x=4&y=3");
            post("/input", "kind=up&v=1&x=4&y=3");
            post("/text?op=compose&owner=2", "输入");
            if prior_tick {
                post("/tick", "");
            }
            post(
                &format!("/input?owner={}", marked_owner.0),
                &format!("kind=down&v=1&x={x}&y=3"),
            );
            post("/input", &format!("kind=up&v=1&x={x}&y=3"));
            let (_, bytes) = http_request(
                addr,
                &format!("GET /trace HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
            );
            stop.store(true, Ordering::Relaxed);
            let (events, samples, pixels) = handle.join().unwrap();
            let expected = [vec![Press(A, false), Compose], suffix.clone()].concat();
            assert_eq!(events, expected, "{layout:?} x={x}");
            assert_eq!(samples, 5 + usize::from(prior_tick));
            let trace = String::from_utf8(bytes).unwrap();
            let mut store = Box::new(Storage::new());
            let mut replay = AppSession::<Editors>::new(
                &mut store,
                Model::new(layout),
                FontSet::single(MEDIUM_6X10),
                size,
                InstantMs(0),
                true,
            )
            .unwrap();
            replay_trace(&mut replay, &trace).unwrap();
            assert_eq!(replay.engine().model().events, events, "{layout:?} {trace}");
            // A normal idle /tick need not appear in the trace. The compound press always samples once.
            if !prior_tick || layout != Layout::Fixed {
                assert_eq!(
                    replay.engine().model().timer_samples,
                    samples,
                    "{layout:?} {trace}"
                );
            }
            assert_eq!(replay.screen().words(), pixels, "{layout:?} {trace}");
            if let Some(reference) = &reference {
                assert_eq!(&pixels, reference);
            } else {
                reference = Some(pixels);
            }
        }
    }
}

#[test]
fn preview_composition_cannot_cross_pages_or_scopes_that_reuse_an_editor_key() {
    use liuli::prelude::*;
    use liuli::text::misc_fixed::MEDIUM_6X10;
    use liuli_sim::{session::AppSession, trace::replay_trace};

    use std::sync::{Arc, atomic::AtomicBool};

    const FIELD: Key = Key(7);
    struct Model {
        page: u8,
        switches: u8,
        round_trip: bool,
        modal: bool,
        fail_build: Arc<AtomicBool>,
        events: Vec<(u8, String)>,
    }
    impl Model {
        fn new(round_trip: bool, modal: bool) -> Self {
            Self {
                page: 0,
                switches: 0,
                round_trip,
                modal,
                fail_build: Arc::default(),
                events: Vec::new(),
            }
        }
    }
    struct ReusedField;
    impl App for ReusedField {
        type Model = Model;
        type ViewState = ();
        type Msg = ();
        fn view(m: &Model) -> impl Scene {
            let color = Rgb565::new(m.page * 16, m.events.len() as u8 * 9, 0);
            layout(Key(1), Props::new().bg(color), |root| {
                let field = |children: &mut Children<'_, '_>| {
                    children.custom(
                        FIELD,
                        NodeProps::new()
                            .size(Length::Px(10), Length::Px(10))
                            .clickable(true)
                            .focusable(true),
                    )
                };
                if m.page == 1 && m.fail_build.load(Ordering::Relaxed) {
                    field(root)?;
                    return field(root);
                }
                if m.modal && m.page == 1 {
                    root.modal(Key(8), NodeProps::new(), field)
                } else {
                    field(root)
                }
            })
        }
        fn page_id(m: &Model) -> u8 {
            if m.modal { 0 } else { m.page }
        }
        fn on_timer(m: &mut Model, _: InstantMs) -> Change {
            if m.switches == 0 {
                return Change::Unchanged;
            }
            m.switches -= 1;
            m.page ^= 1;
            Change::View
        }
        fn on_action(_: &Model, _: UiAction) -> Option<()> {
            None
        }
        fn update(_: &mut Model, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn accepts_text(_: &Model, key: Key) -> bool {
            key == FIELD
        }
        fn update_text(
            m: &mut Model,
            _: Key,
            input: TextInput<'_>,
            _: InstantMs,
        ) -> Option<Change> {
            if matches!(input, TextInput::Compose(_)) {
                m.switches = if m.round_trip { 2 } else { 1 };
            }
            m.events.push((m.page, format!("{input:?}")));
            Some(Change::View)
        }
    }
    let size = Size::new(24, 16);
    for (op, prior_ticks, modal, legacy) in [
        ("commit", 0, false, false),
        ("cancel", 1, false, false),
        ("press", 1, false, false),
        ("commit", 2, false, false),
        ("commit", 0, true, false),
        ("cancel", 1, true, false),
        ("commit", 2, true, false),
        ("commit", 0, false, true),
        ("cancel", 1, true, true),
        ("press", 1, false, true),
        ("commit", 2, false, true),
        ("pending", 0, false, false),
        ("pending", 0, true, true),
    ] {
        let round_trip = prior_ticks == 2;
        let server = PreviewServer::bind(0).unwrap();
        let addr = server.addr();
        let stop = server.stop_handle();
        let model = Model::new(round_trip, modal);
        let fail_build = model.fail_build.clone();
        fail_build.store(op == "pending", Ordering::Relaxed);
        let worker = thread::spawn(move || {
            let mut storage = Box::new(Storage::new());
            let mut peer = AppSession::<ReusedField>::new(
                &mut storage,
                model,
                FontSet::single(MEDIUM_6X10),
                size,
                InstantMs(0),
                true,
            )
            .unwrap();
            server.serve_app(&mut peer).unwrap();
            (
                peer.engine().model().events.clone(),
                peer.screen().words().to_vec(),
            )
        });
        let post = |path: &str, body: &str| {
            let (h, b) = post_form(addr, path, body);
            assert!(h.starts_with("HTTP/1.1 200"), "{h} {b}");
            b
        };
        let owner = |state: &str| {
            assert!(state.contains("\"text_input\":true"), "{state}");
            // On the old protocol a field was addressed solely by key.
            if !legacy {
                format!(
                    "owner=7&generation={}",
                    extract_json_u64(state, "\"text_generation\":")
                )
            } else {
                "owner=7".to_owned()
            }
        };
        post("/input", "kind=down&v=1&x=3&y=3");
        let old = owner(&post("/input", "kind=up&v=1&x=3&y=3"));
        post(&format!("/text?op=compose&{old}"), "输入");
        for _ in 0..prior_ticks {
            post("/tick", "");
        }
        let state = match op {
            "pending" => {
                let (header, _) = post_form(addr, "/tick", "");
                assert!(header.starts_with("HTTP/1.1 400"));
                let (_, state) = http_request(
                    addr,
                    &format!("GET /state HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
                );
                assert!(
                    std::str::from_utf8(&state)
                        .unwrap()
                        .contains("\"text_input\":false")
                );
                post(&format!("/text?op=commit&{old}"), "é🙂");
                fail_build.store(false, Ordering::Relaxed);
                post("/tick", "")
            }
            "press" => {
                post(&format!("/input?{old}"), "kind=down&v=1&x=3&y=3");
                post("/input", "kind=up&v=1&x=3&y=3")
            }
            _ => post(
                &format!("/text?op={op}&{old}"),
                if op == "commit" { "é🙂" } else { "" },
            ),
        };
        let new = owner(&state);
        post(&format!("/text?op=commit&{new}"), "fresh");
        let (_, t) = http_request(
            addr,
            &format!("GET /trace HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
        );
        stop.store(true, Ordering::Relaxed);
        let (events, pixels) = worker.join().unwrap();
        assert_eq!(
            events,
            vec![
                (0, "Compose(\"输入\")".into()),
                (u8::from(!round_trip), "Commit(\"fresh\")".into())
            ],
            "{op} ticks={prior_ticks}"
        );
        if !legacy {
            assert_ne!(
                old, new,
                "a previous incarnation must have its own generation"
            );
        }
        let mut storage = Box::new(Storage::new());
        let mut replay = AppSession::<ReusedField>::new(
            &mut storage,
            Model::new(round_trip, modal),
            FontSet::single(MEDIUM_6X10),
            size,
            InstantMs(0),
            true,
        )
        .unwrap();
        replay_trace(&mut replay, std::str::from_utf8(&t).unwrap()).unwrap();
        assert_eq!(replay.engine().model().events, events);
        assert_eq!(replay.screen().words(), pixels);
    }
}
