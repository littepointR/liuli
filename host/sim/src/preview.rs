use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use liuli::core::layout::TextMeasurer;
use liuli::prelude::*;
use liuli::text::FontProvider;

use crate::clock::ClockController;
use crate::session::{
    AppSession, CompositionRoute, FrameLookupError, FrameSnapshot, TextFailure, rects_to_json,
};
#[cfg(feature = "demos")]
use crate::sim::{SimScenario, SimSession};
use crate::trace::{Trace, parse_input_strict, parse_text};
use liuli::core::node::RetainedTree;

pub use crate::trace::replay_trace;

const PREVIEW_HTML: &str = include_str!("preview.html");
const MAX_HTTP_HEADER_BYTES: usize = 8192;
const MAX_HTTP_BODY_BYTES: usize = 4096;
const MAX_CLOCK_STEP_MS: u64 = 600_000;

#[derive(PartialEq, Eq)]
struct FileStamp {
    modified: Option<SystemTime>,
    len: u64,
}

pub struct FileWatcher {
    paths: Vec<(PathBuf, Option<FileStamp>)>,
    revision: u64,
}

impl FileWatcher {
    pub fn new(paths: Vec<PathBuf>) -> Self {
        let entries = paths
            .into_iter()
            .map(|p| {
                let sig = file_signature(&p);
                (p, sig)
            })
            .collect();
        Self {
            paths: entries,
            revision: 0,
        }
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        for (path, last) in &mut self.paths {
            let cur = file_signature(path);
            if cur != *last {
                *last = cur;
                changed = true;
            }
        }
        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        changed
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn watched_count(&self) -> usize {
        self.paths.len()
    }

    pub fn status_json(&self) -> String {
        format!(
            "{{\"revision\":{},\"watched\":{}}}",
            self.revision,
            self.paths.len()
        )
    }
}

fn file_signature(path: &std::path::Path) -> Option<FileStamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some(FileStamp {
        modified: meta.modified().ok(),
        len: meta.len(),
    })
}

pub struct PreviewServer {
    listener: TcpListener,
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    watch_paths: Vec<PathBuf>,
    #[cfg(feature = "demos")]
    scenario: SimScenario,
}

impl PreviewServer {
    pub fn bind(port: u16) -> Result<Self, String> {
        Self::bind_socket(port)
    }

    #[cfg(feature = "demos")]
    pub fn bind_scenario(port: u16, scenario: SimScenario) -> Result<Self, String> {
        let mut server = Self::bind_socket(port)?;
        server.scenario = scenario;
        Ok(server)
    }

    #[must_use]
    pub fn watch_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.watch_paths.push(path.into());
        self
    }

    fn bind_socket(port: u16) -> Result<Self, String> {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let listener =
            TcpListener::bind(addr).map_err(|e| format!("failed to bind {addr}: {e}"))?;
        let local_addr = listener
            .local_addr()
            .map_err(|e| format!("local_addr failed: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("set_nonblocking failed: {e}"))?;
        Ok(Self {
            listener,
            addr: local_addr,
            stop: Arc::new(AtomicBool::new(false)),
            watch_paths: Vec::new(),
            #[cfg(feature = "demos")]
            scenario: SimScenario::Terminal,
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    #[cfg(feature = "demos")]
    pub fn scenario(&self) -> SimScenario {
        self.scenario
    }

    pub fn stop_handle(&self) -> Arc<AtomicBool> {
        self.stop.clone()
    }

    #[cfg(feature = "demos")]
    pub fn serve(&self) -> Result<(), String> {
        let mut storage = Box::new(Storage::new());
        let mut session = SimSession::new(self.scenario, &mut storage, InstantMs(0), false)?;
        self.serve_session(&mut session)
    }

    pub fn serve_app<A: App, F: FontProvider + TextMeasurer>(
        &self,
        session: &mut AppSession<'_, '_, A, F>,
    ) -> Result<(), String> {
        self.serve_session(session)
    }

    fn serve_session(&self, session: &mut impl PreviewSession) -> Result<(), String> {
        let mut clock = ClockController::new(InstantMs(session.snapshot().now_ms), Instant::now());
        let mut trace = Trace::new();
        let mut composition = PreviewComposition::default();
        let mut watcher = FileWatcher::new(self.watch_paths.clone());
        let mut last_poll = Instant::now();
        while !self.stop.load(Ordering::Relaxed) {
            match self.listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = handle_connection(
                        &mut stream,
                        session,
                        &mut clock,
                        &mut trace,
                        &mut composition,
                        &mut watcher,
                    );
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if !self.watch_paths.is_empty()
                        && last_poll.elapsed() >= Duration::from_millis(200)
                    {
                        watcher.poll();
                        last_poll = Instant::now();
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => return Err(format!("accept failed: {e}")),
            }
        }
        Ok(())
    }
}

trait PreviewSession {
    fn text_owner(&self) -> Option<TextOwner>;
    fn view_pending(&self) -> bool;
    fn source(&self, key: Key) -> Option<&liuli::core::style_source::StyleSource>;
    fn text(
        &mut self,
        now: InstantMs,
        owner: Option<TextOwner>,
        input: TextInput<'_>,
        trace: &mut Trace,
    ) -> Result<(), TextFailure>;
    fn composition_press(
        &mut self,
        now: InstantMs,
        id: PointerId,
        pos: Point,
        owner: Option<TextOwner>,
        trace: &mut Trace,
    ) -> Result<(), TextFailure>;
    fn frame_report(&self, id: u64) -> Option<&str>;
    fn step(
        &mut self,
        now: InstantMs,
        input: Option<RawInput>,
        verify: bool,
        trace: Option<&mut Trace>,
    ) -> Result<&FrameSnapshot, String>;
    fn next_wakeup(&self, now: InstantMs) -> NextWakeup;
    fn png_for_frame(&self, id: Option<u64>) -> Result<(u64, &[u8]), FrameLookupError>;
    fn state_json(&self, paused: bool, rate: u32) -> String;
    fn profile_json(&self) -> String;
    fn tree(&self) -> &RetainedTree;
    fn focus_summary(&self) -> String;
    fn snapshot(&self) -> &FrameSnapshot;
    fn size(&self) -> (u32, u32);
}
fn format_focus_summary(focus: &liuli::core::focus::FocusState, tree: &RetainedTree) -> String {
    let focused = focus.focused_key().map(|k| k.0);
    let scope_key =
        liuli::core::focus::active_scope_root(tree).map(|r| tree.nodes[r as usize].key.0);
    format!(
        "key={focused:?} ring={} editing={} seg={} scope={scope_key:?} overlays={}",
        focus.ring_visible,
        focus.editing,
        focus.edit_segment,
        tree.overlay_slots().len(),
    )
}
#[cfg(feature = "demos")]
impl PreviewSession for SimSession<'_> {
    fn text_owner(&self) -> Option<TextOwner> {
        match self {
            SimSession::Settings(s) => s.engine().text_owner(),
            SimSession::Terminal(s) => s.engine().text_owner(),
        }
    }
    fn view_pending(&self) -> bool {
        match self {
            SimSession::Settings(s) => s.engine().view_pending(),
            SimSession::Terminal(s) => s.engine().view_pending(),
        }
    }
    fn text(
        &mut self,
        now: InstantMs,
        owner: Option<TextOwner>,
        input: TextInput<'_>,
        trace: &mut Trace,
    ) -> Result<(), TextFailure> {
        match self {
            SimSession::Settings(s) => {
                s.text_for_with_receipt(now, owner, input, false, Some(trace))
            }
            SimSession::Terminal(s) => {
                s.text_for_with_receipt(now, owner, input, false, Some(trace))
            }
        }
    }
    fn composition_press(
        &mut self,
        now: InstantMs,
        id: PointerId,
        pos: Point,
        owner: Option<TextOwner>,
        trace: &mut Trace,
    ) -> Result<(), TextFailure> {
        let route = CompositionRoute::Owner(owner);
        match self {
            SimSession::Settings(s) => s
                .composition_press(now, id, pos, route, false, Some(trace))
                .map(|_| ()),
            SimSession::Terminal(s) => s
                .composition_press(now, id, pos, route, false, Some(trace))
                .map(|_| ()),
        }
    }
    fn source(&self, key: Key) -> Option<&liuli::core::style_source::StyleSource> {
        match self {
            SimSession::Settings(s) => s.engine().style_source(key),
            SimSession::Terminal(s) => s.engine().style_source(key),
        }
    }
    fn frame_report(&self, id: u64) -> Option<&str> {
        match self {
            SimSession::Settings(s) => s.frame_report(id),
            SimSession::Terminal(s) => s.frame_report(id),
        }
    }
    fn step(
        &mut self,
        now: InstantMs,
        input: Option<RawInput>,
        verify: bool,
        trace: Option<&mut Trace>,
    ) -> Result<&FrameSnapshot, String> {
        match self {
            SimSession::Settings(s) => s.step_recorded(now, input, verify, trace),
            SimSession::Terminal(s) => s.step_recorded(now, input, verify, trace),
        }
    }
    fn png_for_frame(&self, id: Option<u64>) -> Result<(u64, &[u8]), FrameLookupError> {
        self.png_for_frame(id)
    }
    fn snapshot(&self) -> &FrameSnapshot {
        self.snapshot()
    }
    fn size(&self) -> (u32, u32) {
        (self.screen().width(), self.screen().height())
    }
    fn tree(&self) -> &RetainedTree {
        self.active_tree()
    }
    fn focus_summary(&self) -> String {
        format_focus_summary(self.focus(), self.active_tree())
    }
    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.next_wakeup(now)
    }
    fn state_json(&self, paused: bool, rate: u32) -> String {
        self.state_json(paused, rate)
    }
    fn profile_json(&self) -> String {
        self.profile_json()
    }
}
impl<A: App, F: FontProvider + TextMeasurer> PreviewSession for AppSession<'_, '_, A, F> {
    fn text_owner(&self) -> Option<TextOwner> {
        self.engine().text_owner()
    }
    fn view_pending(&self) -> bool {
        self.engine().view_pending()
    }
    fn text(
        &mut self,
        now: InstantMs,
        owner: Option<TextOwner>,
        input: TextInput<'_>,
        trace: &mut Trace,
    ) -> Result<(), TextFailure> {
        self.text_for_with_receipt(now, owner, input, false, Some(trace))
    }
    fn composition_press(
        &mut self,
        now: InstantMs,
        id: PointerId,
        pos: Point,
        owner: Option<TextOwner>,
        trace: &mut Trace,
    ) -> Result<(), TextFailure> {
        self.composition_press(
            now,
            id,
            pos,
            CompositionRoute::Owner(owner),
            false,
            Some(trace),
        )
        .map(|_| ())
    }
    fn source(&self, key: Key) -> Option<&liuli::core::style_source::StyleSource> {
        self.engine().style_source(key)
    }
    fn frame_report(&self, id: u64) -> Option<&str> {
        self.frame_report(id)
    }
    fn step(
        &mut self,
        now: InstantMs,
        input: Option<RawInput>,
        verify: bool,
        trace: Option<&mut Trace>,
    ) -> Result<&FrameSnapshot, String> {
        self.step_recorded(now, input, verify, trace)
    }
    fn png_for_frame(&self, id: Option<u64>) -> Result<(u64, &[u8]), FrameLookupError> {
        self.png_for_frame(id)
    }
    fn snapshot(&self) -> &FrameSnapshot {
        self.snapshot()
    }
    fn size(&self) -> (u32, u32) {
        (self.screen().width(), self.screen().height())
    }
    fn tree(&self) -> &RetainedTree {
        self.engine().active_tree()
    }
    fn focus_summary(&self) -> String {
        format_focus_summary(self.engine().focus(), self.engine().active_tree())
    }
    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.engine().next_wakeup(now, false)
    }
    fn state_json(&self, paused: bool, rate: u32) -> String {
        let frame = self.snapshot();
        let engine = self.engine();
        let tree = engine.active_tree();
        let focus = engine
            .focus()
            .focused_key()
            .map_or("null".into(), |k| k.0.to_string());
        let capture = engine
            .pointer()
            .captured_id()
            .filter(|id| tree.is_id_valid(*id))
            .map_or("null".into(), |id| {
                tree.nodes[id.slot() as usize].key.0.to_string()
            });
        format!(
            r#"{{"frame_id":{},"now_ms":{},"paused":{},"rate_x":{},"measured_nodes":{},"pixels_sent":{},"damage":{},"band_rects":{},"focus":{focus},"ring_visible":{},"capture":{capture},"text_input":{},"active_nodes":{},"commands":{},"text_bytes":{}}}"#,
            frame.frame_id,
            frame.now_ms,
            paused,
            rate,
            frame.measured_nodes,
            frame.pixels_sent,
            rects_to_json(&frame.damage),
            rects_to_json(&frame.band_rects),
            engine.focus().ring_visible,
            engine.text_owner().is_some(),
            tree.active_count,
            engine.active_commands().count,
            tree.text_len
        )
    }
    fn profile_json(&self) -> String {
        self.profile_json()
    }
}

struct ParsedRequest {
    method: String,
    path: String,
    query: String,
    body: String,
}

enum ReadRequestOutcome {
    Empty,
    Request(ParsedRequest),
    BadRequest(String),
}

fn read_http_request(stream: &mut TcpStream) -> std::io::Result<ReadRequestOutcome> {
    let mut raw = Vec::with_capacity(512);
    let mut chunk = [0u8; 1024];
    let mut header_end: Option<usize> = None;

    while header_end.is_none() {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            if raw.is_empty() {
                return Ok(ReadRequestOutcome::Empty);
            }
            return Ok(ReadRequestOutcome::BadRequest(
                "incomplete HTTP headers".into(),
            ));
        }
        raw.extend_from_slice(&chunk[..n]);
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = Some(pos);
            break;
        }
        if raw.len() > MAX_HTTP_HEADER_BYTES {
            return Ok(ReadRequestOutcome::BadRequest(
                "HTTP header section exceeds limit".into(),
            ));
        }
    }

    let hdr_end = header_end.unwrap();
    if hdr_end > MAX_HTTP_HEADER_BYTES {
        return Ok(ReadRequestOutcome::BadRequest(
            "HTTP header section exceeds limit".into(),
        ));
    }

    let header_str = match std::str::from_utf8(&raw[..hdr_end]) {
        Ok(s) => s,
        Err(_) => {
            return Ok(ReadRequestOutcome::BadRequest(
                "non-UTF8 HTTP headers".into(),
            ));
        }
    };

    let mut lines = header_str.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let Some(method) = parts.next() else {
        return Ok(ReadRequestOutcome::BadRequest("missing HTTP method".into()));
    };
    let Some(raw_target) = parts.next() else {
        return Ok(ReadRequestOutcome::BadRequest("missing HTTP target".into()));
    };

    let (path, query) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target, ""),
    };

    let mut content_length: Option<usize> = None;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            return Ok(ReadRequestOutcome::BadRequest(
                "malformed HTTP header line".into(),
            ));
        };
        if name.trim().eq_ignore_ascii_case("content-length") {
            let parsed: usize = match value.trim().parse() {
                Ok(n) => n,
                Err(_) => {
                    return Ok(ReadRequestOutcome::BadRequest(
                        "invalid Content-Length header".into(),
                    ));
                }
            };
            if parsed > MAX_HTTP_BODY_BYTES {
                return Ok(ReadRequestOutcome::BadRequest(
                    "Content-Length exceeds 4096 bytes".into(),
                ));
            }
            if let Some(prev) = content_length
                && prev != parsed
            {
                return Ok(ReadRequestOutcome::BadRequest(
                    "conflicting Content-Length headers".into(),
                ));
            }
            content_length = Some(parsed);
        }
    }

    let expected_body_len = content_length.unwrap_or(0);
    let body_start = hdr_end + 4;
    let total_needed = body_start + expected_body_len;
    let method_owned = method.to_string();
    let path_owned = path.to_string();
    let query_owned = query.to_string();

    while raw.len() < total_needed {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(ReadRequestOutcome::BadRequest(
                "unexpected EOF reading HTTP body".into(),
            ));
        }
        raw.extend_from_slice(&chunk[..n]);
    }

    let body_slice = &raw[body_start..body_start + expected_body_len];
    let body = match std::str::from_utf8(body_slice) {
        Ok(s) => s.to_string(),
        Err(_) => return Ok(ReadRequestOutcome::BadRequest("non-UTF8 HTTP body".into())),
    };

    Ok(ReadRequestOutcome::Request(ParsedRequest {
        method: method_owned,
        path: path_owned,
        query: query_owned,
        body,
    }))
}

// Pick the last painted visible descendant in z-order, including non-interactive labels and custom paint.
fn pick_visible_subtree(tree: &RetainedTree, slot: u16, point: Point) -> Option<u16> {
    let node = &tree.nodes[usize::from(slot)];
    if !node.occupied
        || !node.props.visible()
        || tree
            .effects
            .get(usize::from(slot))
            .layer()
            .is_some_and(|l| l.opacity == 0)
    {
        return None;
    }
    let mut hit = tree
        .local_point(slot, point)
        .is_some_and(|p| node.visible_rect.contains_point(p))
        .then_some(slot);
    let mut children: Vec<(u16, i16)> = Vec::new();
    let mut child = node.first_child.get_u16();
    while let Some(c) = child {
        let cn = &tree.nodes[usize::from(c)];
        if !(liuli::core::node::HAS_OVERLAY_POOL && cn.kind == liuli::prelude::NodeKind::Modal) {
            children.push((c, tree.child_effective_z(node.kind, usize::from(c))));
        }
        child = cn.next_sibling.get_u16();
    }
    children.sort_by_key(|&(_, z)| z);
    for (c, _) in children {
        hit = pick_visible_subtree(tree, c, point).or(hit);
    }
    hit
}

fn pick_visible_topmost(tree: &RetainedTree, scope_root: u16, point: Point) -> Option<u16> {
    let modal_slot = tree.modal.get_u16();
    let mut overlays: Vec<(i16, usize, u16)> = tree
        .overlay_slots()
        .iter()
        .enumerate()
        .filter_map(|(decl_idx, link)| {
            link.get_u16()
                .map(|ov| (tree.overlay_z_index(usize::from(ov)), decl_idx, ov))
        })
        .collect();
    overlays.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

    for (_, _, ov) in overlays {
        if Some(ov) == modal_slot && modal_slot == Some(scope_root) {
            break;
        }
        if ov == scope_root {
            continue;
        }
        let ov_node = &tree.nodes[usize::from(ov)];
        if !ov_node.props.overlay_policy().traps_focus()
            && let Some(hit) = pick_visible_subtree(tree, ov, point)
        {
            let transparent_wrapper = hit == ov
                && ov_node.props.bg().is_none()
                && ov_node.props.border_width == 0
                && !ov_node.props.clickable()
                && !tree.part_style(ov_node.key).has_painter()
                && tree.effects.get(usize::from(ov)) == liuli::prelude::SurfaceStyle::FLAT;
            if !transparent_wrapper {
                return Some(hit);
            }
        }
    }
    pick_visible_subtree(tree, scope_root, point)
}
fn handle_connection(
    stream: &mut TcpStream,
    session: &mut impl PreviewSession,
    clock: &mut ClockController,
    trace: &mut Trace,
    composition: &mut PreviewComposition,
    watcher: &mut FileWatcher,
) -> std::io::Result<()> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));

    let req = match read_http_request(stream)? {
        ReadRequestOutcome::Empty => return Ok(()),
        ReadRequestOutcome::BadRequest(msg) => {
            return write_http(stream, "400 Bad Request", "text/plain", &[], msg.as_bytes());
        }
        ReadRequestOutcome::Request(r) => r,
    };

    composition.observe(session);
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => {
            let (w, h) = session.size();
            let html = PREVIEW_HTML
                .replace("SCREEN_WIDTH", &w.to_string())
                .replace("SCREEN_HEIGHT", &h.to_string());
            write_http(
                stream,
                "200 OK",
                "text/html; charset=utf-8",
                &[],
                html.as_bytes(),
            )
        }
        ("GET", "/trace") => {
            if trace.is_overflowed() {
                return write_http(
                    stream,
                    "409 Conflict",
                    "text/plain",
                    &[],
                    b"trace capacity exceeded; restart preview for a new recording",
                );
            }
            write_http(
                stream,
                "200 OK",
                "text/plain; charset=utf-8",
                b"Content-Disposition: attachment; filename=liuli.trace\r\n",
                trace.as_bytes(),
            )
        }
        ("GET", "/inspect") => {
            let Some((x, y)) = req
                .query
                .strip_prefix("x=")
                .and_then(|q| q.split_once("&y="))
                .and_then(|(x, y)| Some((x.parse::<i32>().ok()?, y.parse::<i32>().ok()?)))
            else {
                return write_http(
                    stream,
                    "400 Bad Request",
                    "text/plain",
                    &[],
                    b"expected x and y",
                );
            };
            let tree = session.tree();
            let point = Point::new(x, y);
            let scope = liuli::core::focus::active_scope_root(tree);
            let hit = liuli::core::focus::hit_test_interactive(tree, point);
            let mut chain = vec![format!(
                "input_target={:?} focus=({})",
                hit.map(|slot| tree.nodes[usize::from(slot)].key),
                session.focus_summary(),
            )];
            let mut current = scope.and_then(|root| pick_visible_topmost(tree, root, point));
            while let Some(slot) = current {
                let node = &tree.nodes[slot as usize];
                let projected = tree.projected_rect(slot, node.visible_rect);
                chain.push(format!(
                    "key={} {:?} width={:?} height={:?} measured={:?} layout={:?} clip={:?} visible={:?} projected={:?} font={:?} fg={:?} bg={:?}",
                    node.key.0,
                    node.kind,
                    node.props.width_len(),
                    node.props.height_len(),
                    node.measured_size,
                    node.layout_rect,
                    node.clip_rect,
                    node.visible_rect,
                    projected,
                    node.props.font(),
                    node.props.fg,
                    node.props.bg()
                ));
                let z = node.parent.get_u16().map_or(0, |p| {
                    tree.child_effective_z(tree.nodes[usize::from(p)].kind, usize::from(slot))
                });
                let spec = node.props.input_spec();
                let focus_scope = node.props.focus_scope();
                let overlay_policy = node.props.overlay_policy();
                let hit_slop = tree.layout_extras.hit_slop(slot as usize);
                let paint_overflow = tree.layout_extras.paint_overflow(slot as usize);
                if z != 0
                    || !matches!(focus_scope, liuli::prelude::FocusScope::None)
                    || !matches!(overlay_policy, liuli::prelude::OverlayPolicy::Modal)
                    || spec != liuli::prelude::InputSpec::READ_ONLY
                    || hit_slop != 0
                    || paint_overflow != 0
                {
                    chain.push(format!(
                        "  meta z={z} focus_scope={focus_scope:?} overlay={overlay_policy:?} input=(focus={},click={},edit={},repeat={},long={},swipe={},cap={:?},seg={}) hit_slop={hit_slop} paint_overflow={paint_overflow}",
                        spec.focusable,
                        spec.clickable,
                        spec.editable,
                        spec.repeatable,
                        spec.long_press,
                        spec.swipeable,
                        spec.pointer_capture,
                        spec.segments,
                    ));
                }
                if node.kind.is_scroll_view() {
                    chain.push(format!(
                        "  scroll y={} content_h={} limit={:?} policy={:?}",
                        node.scroll_y,
                        node.content_height,
                        node.scroll_limit(),
                        node.props.scroll_policy(),
                    ));
                }
                let text = tree.text_str(node.props.text());
                let tc = tree.text_cache(slot as usize);
                if !text.is_empty() || tc.valid() {
                    chain.push(format!(
                        "  text={text:?} cache=(valid={},size={:?},lines={},wrap_w={},align={:?})",
                        tc.valid(),
                        tc.size(),
                        tc.lines(),
                        tc.wrap_width(),
                        tc.align(),
                    ));
                }
                if let Some(ring) = tree.focus_outline(node.key) {
                    use liuli::prelude::{FocusTarget, HitArea, Outline};
                    let part = match node.props.geometry.map(|g| g.focus) {
                        Some(FocusTarget::Part(target)) => Some(target.part),
                        _ => None,
                    };
                    let shape = match ring.shape {
                        Outline::Path(_, rule) => format!("Path({rule:?})"),
                        shape => format!("{shape:?}"),
                    };
                    let hit = node.props.geometry.map_or(HitArea::Inherit, |g| g.hit);
                    chain.push(format!(
                        "  focus_shape={shape} part={part:?} body={:?} focus_bounds={:?} outer={} width={} hit_policy={hit:?}",
                        ring.body, ring.bounds, ring.outer, node.props.focus_ring().width
                    ));
                }
                let part_style = tree.part_style(node.key);
                if let Some(tab) = node.active_tab() {
                    chain.push(format!("  active_tab={}", tab.0));
                } else if node.kind == liuli::prelude::NodeKind::Tab {
                    chain.push(format!(
                        "  selected={} title={:?} indicator={:?} motion={:?} indicator_color={:?} inset={} radius={} divider_height={}",
                        node.props.checked(),
                        tree.text_str(node.props.text()), part_style.indicator_layout(), part_style.indicator_transition,
                        part_style.indicator_color().unwrap_or(node.props.accent), part_style.indicator_inset().unwrap_or(0),
                        part_style.indicator_radius().unwrap_or(0), part_style.track_thickness().unwrap_or(1)
                    ));
                }
                if !part_style.is_empty() || part_style.has_painter() {
                    chain.push(format!(
                        "  part_style present=0x{:08x} painter={} indicator={:?} corners={:?}",
                        part_style.present,
                        part_style.has_painter(),
                        part_style.indicator_layout(),
                        part_style.corner_radii(),
                    ));
                }
                let effect = tree.effects.get(usize::from(slot));
                if effect != liuli::prelude::SurfaceStyle::FLAT {
                    chain.push(format!(
                        "  surface={effect:?} local_pointer={:?}",
                        tree.local_point(slot, point)
                    ));
                }
                if let Some(source) = session.source(node.key) {
                    let mut line = format!(
                        "  style={} declaration={}",
                        source.theme,
                        source
                            .declaration
                            .map_or_else(|| "unknown".into(), |l| l.to_string())
                    );
                    if let Some(v) = source.variant {
                        line.push_str(&format!(" variant={v}"));
                    }
                    if let Some(m) = source.material {
                        line.push_str(&format!(" material={m}"));
                    }
                    chain.push(line);
                    for (token, location) in source.override_entries() {
                        chain.push(format!("  {token} override={location}"));
                    }
                }
                current = node.parent.get_u16();
            }
            write_http(
                stream,
                "200 OK",
                "text/plain; charset=utf-8",
                &[],
                chain.join("\n").as_bytes(),
            )
        }
        ("GET", "/diagnostics") => {
            let id = match parse_frame_query(&req.query) {
                Ok(id) => id.unwrap_or(session.snapshot().frame_id),
                Err(e) => {
                    return write_http(stream, "400 Bad Request", "text/plain", &[], e.as_bytes());
                }
            };
            match session.frame_report(id) {
                Some(text) => write_http(
                    stream,
                    "200 OK",
                    "text/plain; charset=utf-8",
                    &[],
                    text.as_bytes(),
                ),
                None => write_http(
                    stream,
                    "404 Not Found",
                    "text/plain",
                    &[],
                    b"frame diagnostics unavailable",
                ),
            }
        }
        ("GET", "/state") => {
            let json = composition.state_json(session, clock);
            write_http(
                stream,
                "200 OK",
                "application/json; charset=utf-8",
                &[],
                json.as_bytes(),
            )
        }
        ("GET", "/api/profile") => {
            let json = session.profile_json();
            write_http(
                stream,
                "200 OK",
                "application/json; charset=utf-8",
                &[],
                json.as_bytes(),
            )
        }
        ("GET", "/api/watch") => {
            watcher.poll();
            let json = watcher.status_json();
            write_http(
                stream,
                "200 OK",
                "application/json; charset=utf-8",
                &[],
                json.as_bytes(),
            )
        }
        ("GET", "/frame.png") => {
            let frame_req = match parse_frame_query(&req.query) {
                Ok(f) => f,
                Err(msg) => {
                    return write_http(
                        stream,
                        "400 Bad Request",
                        "text/plain",
                        &[],
                        msg.as_bytes(),
                    );
                }
            };
            match session.png_for_frame(frame_req) {
                Ok((fid, png)) => {
                    let hdr = format!("X-Liuli-Frame-Id: {fid}\r\n");
                    write_http(stream, "200 OK", "image/png", hdr.as_bytes(), png)
                }
                Err(FrameLookupError::Expired) => write_http(
                    stream,
                    "410 Gone",
                    "text/plain",
                    &[],
                    b"requested frame snapshot expired from ring buffer",
                ),
                Err(FrameLookupError::NotFound) => write_http(
                    stream,
                    "404 Not Found",
                    "text/plain",
                    &[],
                    b"requested frame not found",
                ),
            }
        }
        ("POST", "/tick") => {
            let now = clock.sample_wall(Instant::now());
            if let Err(err) = composition
                .finish(session, trace, now)
                .and_then(|()| session.step(now, None, false, Some(trace)).map(|_| ()))
            {
                return write_http(stream, "400 Bad Request", "text/plain", &[], err.as_bytes());
            }
            let json = composition.state_json(session, clock);
            write_http(
                stream,
                "200 OK",
                "application/json; charset=utf-8",
                &[],
                json.as_bytes(),
            )
        }
        ("POST", "/text") => {
            let (op, owner) = match ime_query(&req.query) {
                Ok(params) => params,
                Err(err) => {
                    return write_http(
                        stream,
                        "400 Bad Request",
                        "text/plain",
                        &[],
                        err.as_bytes(),
                    );
                }
            };
            let now = clock.sample_wall(Instant::now());
            let input = match parse_text(op, &req.body) {
                Ok(inp) => inp,
                Err(err) => {
                    return write_http(
                        stream,
                        "400 Bad Request",
                        "text/plain",
                        &[],
                        err.as_bytes(),
                    );
                }
            };
            if let Err(err) = composition.text(session, trace, now, owner, input) {
                return write_http(stream, "400 Bad Request", "text/plain", &[], err.as_bytes());
            }
            let json = composition.state_json(session, clock);
            write_http(
                stream,
                "200 OK",
                "application/json; charset=utf-8",
                &[],
                json.as_bytes(),
            )
        }
        ("POST", "/input") => {
            let input = match parse_input_strict(&req.body) {
                Ok(inp) => inp,
                Err(msg) => {
                    return write_http(
                        stream,
                        "400 Bad Request",
                        "text/plain",
                        &[],
                        msg.as_bytes(),
                    );
                }
            };
            let now = clock.sample_wall(Instant::now());
            let (_, owner) = match ime_query(&req.query) {
                Ok(params) => params,
                Err(err) => {
                    return write_http(
                        stream,
                        "400 Bad Request",
                        "text/plain",
                        &[],
                        err.as_bytes(),
                    );
                }
            };
            if let Err(err) = composition.press_or_input(session, trace, now, input, owner) {
                return write_http(stream, "400 Bad Request", "text/plain", &[], err.as_bytes());
            }
            let json = composition.state_json(session, clock);
            write_http(
                stream,
                "200 OK",
                "application/json; charset=utf-8",
                &[],
                json.as_bytes(),
            )
        }
        ("POST", "/clock") => {
            let wall = Instant::now();
            match handle_clock_op(&req.body, wall, clock, session, trace)
                .and_then(|()| composition.finish(session, trace, clock.now()))
            {
                Ok(()) => {
                    let json = composition.state_json(session, clock);
                    write_http(
                        stream,
                        "200 OK",
                        "application/json; charset=utf-8",
                        &[],
                        json.as_bytes(),
                    )
                }
                Err(msg) => {
                    write_http(stream, "400 Bad Request", "text/plain", &[], msg.as_bytes())
                }
            }
        }
        _ => write_http(stream, "404 Not Found", "text/plain", &[], b"not found"),
    }
}

#[derive(Copy, Clone)]
struct RequestedEditor {
    key: Key,
    generation: Option<u64>,
}

fn ime_query(query: &str) -> Result<(&str, Option<RequestedEditor>), &'static str> {
    let mut op = "";
    let mut owner = None;
    let mut generation = None;
    for pair in query.split('&').filter(|s| !s.is_empty()) {
        match pair.split_once('=') {
            Some(("op", v)) => op = v,
            Some(("owner", v)) if owner.is_none() => {
                owner = Some(Key(v.parse().map_err(|_| "invalid text owner")?));
            }
            Some(("generation", v)) if generation.is_none() => {
                generation = Some(v.parse().map_err(|_| "invalid text generation")?);
            }
            _ => return Err("invalid preview input query"),
        }
    }
    if generation.is_some() && owner.is_none() {
        return Err("text generation requires an owner");
    }
    Ok((op, owner.map(|key| RequestedEditor { key, generation })))
}

// The browser relinquishes its composition when it sends a press with an owner or a
// blur cancellation. Keep only an undelivered cancellation. A rejected press must
// never become a new press later, after the finger has already lifted.
#[derive(Default)]
struct PreviewComposition {
    owner: Option<TextOwner>,
    generation: u64,
    legacy_composition: Option<RequestedEditor>,
    pending_cancel: Option<TextOwner>,
}

impl PreviewComposition {
    fn observe(&mut self, session: &impl PreviewSession) {
        let owner = session.text_owner();
        if owner.is_none() && session.view_pending() {
            return;
        }
        if self.owner != owner {
            self.owner = owner;
            self.generation = self.generation.wrapping_add(1);
            self.pending_cancel = None;
        }
    }

    fn state_json(&mut self, session: &impl PreviewSession, clock: &ClockController) -> String {
        self.observe(session);
        let mut state = session.state_json(clock.is_paused(), clock.rate());
        state.insert_str(1, &format!("\"text_generation\":{},", self.generation));
        state
    }

    fn resolve(&self, request: RequestedEditor) -> Option<TextOwner> {
        self.owner.filter(|editor| {
            editor.key == request.key && request.generation.is_none_or(|n| n == self.generation)
        })
    }

    // Key-only clients start a transaction with their first preedit. Keep its
    // original generation through subsequent updates and the terminal event.
    fn composition_request(
        &mut self,
        request: RequestedEditor,
        continuing: bool,
    ) -> RequestedEditor {
        if request.generation.is_some() {
            return request;
        }
        if let Some(stored) = self.legacy_composition.filter(|r| r.key == request.key) {
            if !continuing {
                self.legacy_composition = None;
            }
            return stored;
        }
        if continuing && self.resolve(request).is_some() {
            let stored = RequestedEditor {
                generation: Some(self.generation),
                ..request
            };
            self.legacy_composition = Some(stored);
            return stored;
        }
        request
    }

    fn finish(
        &mut self,
        session: &mut impl PreviewSession,
        trace: &mut Trace,
        now: InstantMs,
    ) -> Result<(), String> {
        let Some(owner) = self.pending_cancel else {
            return Ok(());
        };
        let result = session.text(now, Some(owner), TextInput::Cancel, trace);
        if !matches!(&result, Err(error) if error.retry_for_owner) {
            // An editor that lost focus also resolves the owner-guarded request.
            self.pending_cancel = None;
        }
        result.map_err(|error| error.message)
    }

    fn text(
        &mut self,
        session: &mut impl PreviewSession,
        trace: &mut Trace,
        now: InstantMs,
        request: Option<RequestedEditor>,
        input: TextInput<'_>,
    ) -> Result<(), String> {
        let request = request.map(|r| match input {
            TextInput::Compose(_) => self.composition_request(r, true),
            TextInput::Commit(_) | TextInput::Cancel => self.composition_request(r, false),
            _ => r,
        });
        let owner = request.and_then(|r| self.resolve(r));
        if request.is_some() && owner.is_none() {
            return self.finish(session, trace, now);
        }
        let cancel_owner = owner.filter(|_| matches!(input, TextInput::Cancel));
        if self.pending_cancel.is_some() && self.pending_cancel == cancel_owner {
            return self.finish(session, trace, now);
        }
        let previous = self.finish(session, trace, now);
        if self.pending_cancel.is_some() {
            return previous;
        }
        let next = if cancel_owner.is_some() {
            self.pending_cancel = cancel_owner;
            self.finish(session, trace, now)
        } else {
            session
                .text(now, owner, input, trace)
                .map_err(|error| error.message)
        };
        previous.and(next)
    }

    fn press_or_input(
        &mut self,
        session: &mut impl PreviewSession,
        trace: &mut Trace,
        now: InstantMs,
        input: RawInput,
        request: Option<RequestedEditor>,
    ) -> Result<(), String> {
        if request.is_some() && !matches!(input, RawInput::PointerDown { .. }) {
            return Err("composition owner requires a pointer down".into());
        }
        let previous = self.finish(session, trace, now);
        let release =
            input.is_cancel() || matches!(input, RawInput::PointerUp { .. } | RawInput::KeyUp(_));
        if self.pending_cancel.is_some() && !release {
            return previous;
        }
        let (RawInput::PointerDown { id, pos }, Some(request)) = (input, request) else {
            let step = session
                .step(now, Some(input), false, Some(trace))
                .map(|_| ());
            return previous.and(step);
        };
        let request = self.composition_request(request, false);
        let owner = self.resolve(request);
        let result = session.composition_press(now, id, pos, owner, trace);
        if matches!(&result,Err(error) if error.retry_for_owner) {
            self.pending_cancel = owner;
        }
        previous.and(result.map_err(|error| error.message))
    }
}

fn parse_frame_query(query: &str) -> Result<Option<u64>, String> {
    if query.is_empty() {
        return Ok(None);
    }
    let mut frame_id: Option<u64> = None;
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let Some((k, v)) = pair.split_once('=') else {
            return Err("malformed query parameter".into());
        };
        if k == "frame" {
            let parsed: u64 = v
                .parse()
                .map_err(|_| format!("invalid frame query parameter '{v}'"))?;
            frame_id = Some(parsed);
        }
    }
    Ok(frame_id)
}

fn handle_clock_op(
    body: &str,
    wall: Instant,
    clock: &mut ClockController,
    session: &mut impl PreviewSession,
    trace: &mut Trace,
) -> Result<(), String> {
    let mut op: Option<&str> = None;
    let mut ms: Option<u64> = None;
    let mut v: Option<u32> = None;

    for pair in body.trim().split('&') {
        if pair.is_empty() {
            continue;
        }
        let Some((k, val)) = pair.split_once('=') else {
            return Err("malformed form pair in /clock body".into());
        };
        match k {
            "op" => op = Some(val),
            "ms" => {
                ms = Some(
                    val.parse::<u64>()
                        .map_err(|_| format!("invalid ms='{val}'"))?,
                );
            }
            "v" => {
                v = Some(
                    val.parse::<u32>()
                        .map_err(|_| format!("invalid v='{val}'"))?,
                );
            }
            other => return Err(format!("unknown /clock field '{other}'")),
        }
    }

    match op {
        Some("pause") => {
            clock.pause(wall);
            trace.record_tick(clock.now());
            session.step(clock.now(), None, false, None)?;
            Ok(())
        }
        Some("resume") => {
            clock.resume(wall);
            Ok(())
        }
        Some("step") => {
            let delta = ms.ok_or_else(|| "missing 'ms' for /clock step".to_string())?;
            if delta > MAX_CLOCK_STEP_MS {
                return Err(format!("step ms={delta} exceeds {MAX_CLOCK_STEP_MS}"));
            }
            let target = clock.step_ms(delta, wall);
            trace.record_tick(target);
            session.step(target, None, false, None)?;
            Ok(())
        }
        Some("next_deadline") => {
            let wakeup = session.next_wakeup(clock.now());
            let target = clock.jump_next_deadline(wakeup, wall);
            trace.record_tick(target);
            session.step(target, None, false, None)?;
            Ok(())
        }
        Some("rate") => {
            let rate = v.ok_or_else(|| "missing 'v' for /clock rate".to_string())?;
            clock.set_rate(rate, wall)?;
            Ok(())
        }
        Some(other) => Err(format!("unknown /clock op '{other}'")),
        None => Err("missing 'op' in /clock body".into()),
    }
}

fn write_http(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    extra_headers: &[u8],
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(extra_headers)?;
    stream.write_all(b"\r\n")?;
    stream.write_all(body)?;
    stream.flush()
}
