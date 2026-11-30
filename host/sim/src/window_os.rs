use std::time::Duration;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum OsKey {
    Up,
    Down,
    Left,
    Right,
    Tab { shift: bool },
    Enter,
    Escape,
    Backspace,
    Minus,
    Equals,
    BracketLeft,
    BracketRight,
    F(u8),
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum OsEvent {
    PointerDown { x: i32, y: i32 },
    PointerMove { x: i32, y: i32 },
    PointerUp { x: i32, y: i32 },
    RightDown,
    RightUp,
    Wheel { detents: i16 },
    KeyDown(OsKey),
    KeyUp(OsKey),
    Char(char),
    Resized { width: u32, height: u32 },
    RedrawRequested,
    Closed,
}

pub(crate) struct NativeWindow {
    inner: imp::PlatformWindow,
}

impl NativeWindow {
    pub(crate) fn open(title: &str, width: u32, height: u32) -> Result<Self, String> {
        Ok(Self {
            inner: imp::PlatformWindow::open(title, width, height)?,
        })
    }

    pub(crate) fn client_size(&self) -> (u32, u32) {
        self.inner.client_size()
    }

    pub(crate) fn set_title(&mut self, title: &str) {
        self.inner.set_title(title);
    }

    pub(crate) fn present(&mut self, pixels: &[u32], width: u32, height: u32) {
        self.inner.present(pixels, width, height);
    }

    pub(crate) fn poll_events(&mut self, out: &mut Vec<OsEvent>) {
        self.inner.poll_events(out);
    }

    pub(crate) fn wait_timeout(&mut self, timeout: Option<Duration>) {
        self.inner.wait_timeout(timeout);
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::{OsEvent, OsKey};
    use core::ffi::c_void;
    use std::sync::Once;
    use std::time::Duration;

    type Hwnd = isize;
    type Hdc = isize;
    type Hinstance = isize;
    type Hmenu = isize;
    type Hicon = isize;
    type Hcursor = isize;
    type Hbrush = isize;
    type Wparam = usize;
    type Lparam = isize;
    type Lresult = isize;

    const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
    const CW_USEDEFAULT: i32 = -0x8000_0000;
    const SW_SHOWNORMAL: i32 = 1;
    const SW_SHOWDEFAULT: i32 = 10;
    const PM_REMOVE: u32 = 0x0001;
    const GWLP_USERDATA: i32 = -21;
    const IDC_ARROW: usize = 32512;
    const BLACK_BRUSH: i32 = 4;
    const BI_RGB: u32 = 0;
    const DIB_RGB_COLORS: u32 = 0;
    const SRCCOPY: u32 = 0x00CC_0020;
    const QS_ALLINPUT: u32 = 0x04FF;

    const WM_DESTROY: u32 = 0x0002;
    const WM_SIZE: u32 = 0x0005;
    const WM_PAINT: u32 = 0x000F;
    const WM_CLOSE: u32 = 0x0010;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_KEYUP: u32 = 0x0101;
    const WM_CHAR: u32 = 0x0102;
    const WM_SYSKEYDOWN: u32 = 0x0104;
    const WM_SYSKEYUP: u32 = 0x0105;
    const WM_MOUSEMOVE: u32 = 0x0200;
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_RBUTTONDOWN: u32 = 0x0204;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_MOUSEWHEEL: u32 = 0x020A;

    const VK_BACK: usize = 0x08;
    const VK_TAB: usize = 0x09;
    const VK_RETURN: usize = 0x0D;
    const VK_SHIFT: i32 = 0x10;
    const VK_ESCAPE: usize = 0x1B;
    const VK_LEFT: usize = 0x25;
    const VK_UP: usize = 0x26;
    const VK_RIGHT: usize = 0x27;
    const VK_DOWN: usize = 0x28;
    const VK_F1: usize = 0x70;
    const VK_F12: usize = 0x7B;
    const VK_OEM_PLUS: usize = 0xBB;
    const VK_OEM_MINUS: usize = 0xBD;
    const VK_OEM_4: usize = 0xDB;
    const VK_OEM_6: usize = 0xDD;

    #[repr(C)]
    #[derive(Default)]
    struct PointW {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct RectW {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct MsgW {
        hwnd: Hwnd,
        message: u32,
        w_param: Wparam,
        l_param: Lparam,
        time: u32,
        pt: PointW,
        l_private: u32,
    }

    #[repr(C)]
    struct WndClassExW {
        cb_size: u32,
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: Hinstance,
        h_icon: Hicon,
        h_cursor: Hcursor,
        hbr_background: Hbrush,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
        h_icon_sm: Hicon,
    }

    #[repr(C)]
    struct PaintStructW {
        hdc: Hdc,
        f_erase: i32,
        rc_paint: RectW,
        f_restore: i32,
        f_inc_update: i32,
        rgb_reserved: [u8; 32],
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        bmi_header: BitmapInfoHeader,
        bmi_colors: [u32; 1],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetStockObject(i: i32) -> Hbrush;
        fn StretchDIBits(
            hdc: Hdc,
            x_dest: i32,
            y_dest: i32,
            dest_width: i32,
            dest_height: i32,
            x_src: i32,
            y_src: i32,
            src_width: i32,
            src_height: i32,
            lp_bits: *const c_void,
            lpbmi: *const BitmapInfo,
            i_usage: u32,
            rop: u32,
        ) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetProcessDPIAware() -> i32;
        fn RegisterClassExW(lpwcx: *const WndClassExW) -> u16;
        fn AdjustWindowRectEx(
            lp_rect: *mut RectW,
            dw_style: u32,
            b_menu: i32,
            dw_ex_style: u32,
        ) -> i32;
        fn CreateWindowExW(
            dw_ex_style: u32,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: u32,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            h_wnd_parent: Hwnd,
            h_menu: Hmenu,
            h_instance: Hinstance,
            lp_param: *const c_void,
        ) -> Hwnd;
        fn DestroyWindow(hwnd: Hwnd) -> i32;
        fn ShowWindow(hwnd: Hwnd, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: Hwnd) -> i32;
        fn SetWindowTextW(hwnd: Hwnd, lp_string: *const u16) -> i32;
        fn GetClientRect(hwnd: Hwnd, lp_rect: *mut RectW) -> i32;
        fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult;
        fn PeekMessageW(
            lp_msg: *mut MsgW,
            hwnd: Hwnd,
            w_msg_filter_min: u32,
            w_msg_filter_max: u32,
            w_remove_msg: u32,
        ) -> i32;
        fn TranslateMessage(lp_msg: *const MsgW) -> i32;
        fn DispatchMessageW(lp_msg: *const MsgW) -> Lresult;
        fn MsgWaitForMultipleObjects(
            n_count: u32,
            p_handles: *const isize,
            b_wait_all: i32,
            dw_milliseconds: u32,
            dw_wake_mask: u32,
        ) -> u32;
        fn LoadCursorW(h_instance: Hinstance, lp_cursor_name: *const u16) -> Hcursor;
        fn BeginPaint(hwnd: Hwnd, lp_paint: *mut PaintStructW) -> Hdc;
        fn EndPaint(hwnd: Hwnd, lp_paint: *const PaintStructW) -> i32;
        fn GetDC(hwnd: Hwnd) -> Hdc;
        fn ReleaseDC(hwnd: Hwnd, hdc: Hdc) -> i32;
        fn SetCapture(hwnd: Hwnd) -> Hwnd;
        fn ReleaseCapture() -> i32;
        fn GetKeyState(n_virt_key: i32) -> i16;
        fn SetWindowLongPtrW(hwnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: Hwnd, n_index: i32) -> isize;
    }

    struct WinState {
        client_w: u32,
        client_h: u32,
        buf_w: u32,
        buf_h: u32,
        pixels: Vec<u32>,
        events: Vec<OsEvent>,
        wheel_accum: i32,
        high_surrogate: u16,
    }

    fn utf16_z(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(core::iter::once(0)).collect()
    }

    fn class_name() -> Vec<u16> {
        utf16_z("liuli_sim_window")
    }

    fn blit(hdc: Hdc, buf_w: u32, buf_h: u32, pixels: &[u32]) {
        if hdc == 0
            || buf_w == 0
            || buf_h == 0
            || pixels.len() < (buf_w as usize) * (buf_h as usize)
        {
            return;
        }
        let bmi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: core::mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: buf_w as i32,
                bi_height: -(buf_h as i32),
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [0],
        };
        unsafe {
            StretchDIBits(
                hdc,
                0,
                0,
                buf_w as i32,
                buf_h as i32,
                0,
                0,
                buf_w as i32,
                buf_h as i32,
                pixels.as_ptr().cast(),
                &bmi,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }

    fn map_vk(vk: Wparam, shift: bool) -> Option<OsKey> {
        Some(match vk {
            VK_LEFT => OsKey::Left,
            VK_UP => OsKey::Up,
            VK_RIGHT => OsKey::Right,
            VK_DOWN => OsKey::Down,
            VK_TAB => OsKey::Tab { shift },
            VK_RETURN => OsKey::Enter,
            VK_ESCAPE => OsKey::Escape,
            VK_BACK => OsKey::Backspace,
            VK_OEM_MINUS => OsKey::Minus,
            VK_OEM_PLUS => OsKey::Equals,
            VK_OEM_4 => OsKey::BracketLeft,
            VK_OEM_6 => OsKey::BracketRight,
            n if (VK_F1..=VK_F12).contains(&n) => OsKey::F((n - VK_F1 + 1) as u8),
            _ => return None,
        })
    }

    #[inline]
    fn xy_lparam(lp: Lparam) -> (i32, i32) {
        let x = ((lp as usize & 0xFFFF) as u16) as i16 as i32;
        let y = (((lp as usize >> 16) & 0xFFFF) as u16) as i16 as i32;
        (x, y)
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: Hwnd,
        msg: u32,
        w_param: Wparam,
        l_param: Lparam,
    ) -> Lresult {
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WinState;
        if ptr.is_null() {
            return unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) };
        }
        let state = unsafe { &mut *ptr };
        match msg {
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut ps = PaintStructW {
                    hdc: 0,
                    f_erase: 0,
                    rc_paint: RectW::default(),
                    f_restore: 0,
                    f_inc_update: 0,
                    rgb_reserved: [0; 32],
                };
                let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
                blit(hdc, state.buf_w, state.buf_h, &state.pixels);
                unsafe { EndPaint(hwnd, &ps) };
                state.events.push(OsEvent::RedrawRequested);
                0
            }
            WM_SIZE => {
                let width = ((l_param as usize) & 0xFFFF) as u32;
                let height = (((l_param as usize) >> 16) & 0xFFFF) as u32;
                if width > 0 && height > 0 {
                    state.client_w = width;
                    state.client_h = height;
                    state.events.push(OsEvent::Resized { width, height });
                }
                0
            }
            WM_LBUTTONDOWN => {
                unsafe { SetCapture(hwnd) };
                let (x, y) = xy_lparam(l_param);
                state.events.push(OsEvent::PointerDown { x, y });
                0
            }
            WM_MOUSEMOVE => {
                let (x, y) = xy_lparam(l_param);
                state.events.push(OsEvent::PointerMove { x, y });
                0
            }
            WM_LBUTTONUP => {
                unsafe { ReleaseCapture() };
                let (x, y) = xy_lparam(l_param);
                state.events.push(OsEvent::PointerUp { x, y });
                0
            }
            WM_RBUTTONDOWN => {
                state.events.push(OsEvent::RightDown);
                0
            }
            WM_RBUTTONUP => {
                state.events.push(OsEvent::RightUp);
                0
            }
            WM_MOUSEWHEEL => {
                let delta = ((w_param >> 16) as u16) as i16 as i32;
                state.wheel_accum += delta;
                let detents = (state.wheel_accum / 120) as i16;
                if detents != 0 {
                    state.wheel_accum -= i32::from(detents) * 120;
                    state.events.push(OsEvent::Wheel { detents });
                }
                0
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let shift = unsafe { GetKeyState(VK_SHIFT) } < 0;
                if let Some(key) = map_vk(w_param, shift) {
                    state.events.push(OsEvent::KeyDown(key));
                    return 0;
                }
                unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
            }
            WM_KEYUP | WM_SYSKEYUP => {
                let shift = unsafe { GetKeyState(VK_SHIFT) } < 0;
                if let Some(key) = map_vk(w_param, shift) {
                    state.events.push(OsEvent::KeyUp(key));
                    return 0;
                }
                unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
            }
            WM_CHAR => {
                let unit = (w_param & 0xFFFF) as u16;
                if (0xD800..=0xDBFF).contains(&unit) {
                    state.high_surrogate = unit;
                } else if (0xDC00..=0xDFFF).contains(&unit) {
                    let hi = state.high_surrogate;
                    state.high_surrogate = 0;
                    if (0xD800..=0xDBFF).contains(&hi) {
                        let cp =
                            0x10000 + ((u32::from(hi - 0xD800) << 10) | u32::from(unit - 0xDC00));
                        if let Some(ch) = char::from_u32(cp) {
                            state.events.push(OsEvent::Char(ch));
                        }
                    }
                } else {
                    state.high_surrogate = 0;
                    if unit >= 0x20
                        && let Some(ch) = char::from_u32(u32::from(unit))
                    {
                        state.events.push(OsEvent::Char(ch));
                    }
                }
                0
            }
            WM_CLOSE | WM_DESTROY => {
                state.events.push(OsEvent::Closed);
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
        }
    }

    static INIT_CLASS: Once = Once::new();

    pub(crate) struct PlatformWindow {
        hwnd: Hwnd,
        state: *mut WinState,
    }

    impl PlatformWindow {
        pub(crate) fn open(title: &str, width: u32, height: u32) -> Result<Self, String> {
            let h_instance = unsafe { GetModuleHandleW(core::ptr::null()) };
            let cls = class_name();
            INIT_CLASS.call_once(|| unsafe {
                let _ = SetProcessDPIAware();
                let wc = WndClassExW {
                    cb_size: core::mem::size_of::<WndClassExW>() as u32,
                    style: 0,
                    lpfn_wnd_proc: wnd_proc,
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance,
                    h_icon: 0,
                    h_cursor: LoadCursorW(0, IDC_ARROW as *const u16),
                    hbr_background: GetStockObject(BLACK_BRUSH),
                    lpsz_menu_name: core::ptr::null(),
                    lpsz_class_name: cls.as_ptr(),
                    h_icon_sm: 0,
                };
                RegisterClassExW(&wc);
            });

            let mut rect = RectW {
                left: 0,
                top: 0,
                right: width.max(1) as i32,
                bottom: height.max(1) as i32,
            };
            unsafe {
                AdjustWindowRectEx(&mut rect, WS_OVERLAPPEDWINDOW, 0, 0);
            }
            let title_w = utf16_z(title);
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    cls.as_ptr(),
                    title_w.as_ptr(),
                    WS_OVERLAPPEDWINDOW,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    0,
                    0,
                    h_instance,
                    core::ptr::null(),
                )
            };
            if hwnd == 0 {
                return Err("Win32 CreateWindowExW failed".into());
            }
            let mut cr = RectW::default();
            unsafe {
                GetClientRect(hwnd, &mut cr);
            }
            let state = Box::into_raw(Box::new(WinState {
                client_w: (cr.right - cr.left).max(1) as u32,
                client_h: (cr.bottom - cr.top).max(1) as u32,
                buf_w: 0,
                buf_h: 0,
                pixels: Vec::new(),
                events: Vec::new(),
                wheel_accum: 0,
                high_surrogate: 0,
            }));
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
                ShowWindow(hwnd, SW_SHOWDEFAULT);
                ShowWindow(hwnd, SW_SHOWNORMAL);
                SetForegroundWindow(hwnd);
            }
            Ok(Self { hwnd, state })
        }

        pub(crate) fn client_size(&self) -> (u32, u32) {
            let s = unsafe { &*self.state };
            (s.client_w, s.client_h)
        }

        pub(crate) fn set_title(&mut self, title: &str) {
            let title_w = utf16_z(title);
            unsafe {
                SetWindowTextW(self.hwnd, title_w.as_ptr());
            }
        }

        pub(crate) fn present(&mut self, pixels: &[u32], width: u32, height: u32) {
            let s = unsafe { &mut *self.state };
            s.buf_w = width;
            s.buf_h = height;
            s.pixels.clear();
            s.pixels.extend_from_slice(pixels);
            let hdc = unsafe { GetDC(self.hwnd) };
            if hdc != 0 {
                blit(hdc, width, height, &s.pixels);
                unsafe { ReleaseDC(self.hwnd, hdc) };
            }
        }

        pub(crate) fn poll_events(&mut self, out: &mut Vec<OsEvent>) {
            let mut msg = MsgW::default();
            unsafe {
                while PeekMessageW(&mut msg, self.hwnd, 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            let s = unsafe { &mut *self.state };
            out.append(&mut s.events);
        }

        pub(crate) fn wait_timeout(&mut self, timeout: Option<Duration>) {
            let ms = timeout
                .map(|d| d.as_millis().min(u128::from(u32::MAX - 1)) as u32)
                .unwrap_or(u32::MAX);
            unsafe {
                MsgWaitForMultipleObjects(0, core::ptr::null(), 0, ms, QS_ALLINPUT);
            }
        }
    }

    impl Drop for PlatformWindow {
        fn drop(&mut self) {
            unsafe {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                DestroyWindow(self.hwnd);
                let mut msg = MsgW::default();
                while PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) != 0 {}
                drop(Box::from_raw(self.state));
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{OsEvent, OsKey};
    use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
    use std::ffi::CString;
    use std::time::Duration;

    const RTLD_LAZY: c_int = 1;
    const ZPIXMAP: c_int = 2;
    const POLLIN: i16 = 0x0001;

    const EXPOSURE_MASK: c_long = 1 << 15;
    const KEY_PRESS_MASK: c_long = 1 << 0;
    const KEY_RELEASE_MASK: c_long = 1 << 1;
    const BUTTON_PRESS_MASK: c_long = 1 << 2;
    const BUTTON_RELEASE_MASK: c_long = 1 << 3;
    const POINTER_MOTION_MASK: c_long = 1 << 6;
    const STRUCTURE_NOTIFY_MASK: c_long = 1 << 17;

    const KEY_PRESS: c_int = 2;
    const KEY_RELEASE: c_int = 3;
    const BUTTON_PRESS: c_int = 4;
    const BUTTON_RELEASE: c_int = 5;
    const MOTION_NOTIFY: c_int = 6;
    const EXPOSE: c_int = 12;
    const CONFIGURE_NOTIFY: c_int = 22;
    const CLIENT_MESSAGE: c_int = 33;

    #[repr(C)]
    struct PollFd {
        fd: c_int,
        events: i16,
        revents: i16,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct XKeyEvent {
        type_: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut c_void,
        window: c_ulong,
        root: c_ulong,
        subwindow: c_ulong,
        time: c_ulong,
        x: c_int,
        y: c_int,
        x_root: c_int,
        y_root: c_int,
        state: c_uint,
        keycode: c_uint,
        same_screen: c_int,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct XButtonEvent {
        type_: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut c_void,
        window: c_ulong,
        root: c_ulong,
        subwindow: c_ulong,
        time: c_ulong,
        x: c_int,
        y: c_int,
        x_root: c_int,
        y_root: c_int,
        state: c_uint,
        button: c_uint,
        same_screen: c_int,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct XMotionEvent {
        type_: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut c_void,
        window: c_ulong,
        root: c_ulong,
        subwindow: c_ulong,
        time: c_ulong,
        x: c_int,
        y: c_int,
        x_root: c_int,
        y_root: c_int,
        state: c_uint,
        is_hint: c_char,
        same_screen: c_int,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct XConfigureEvent {
        type_: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut c_void,
        event: c_ulong,
        window: c_ulong,
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
        border_width: c_int,
        above: c_ulong,
        override_redirect: c_int,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct XClientMessageEvent {
        type_: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut c_void,
        window: c_ulong,
        message_type: c_ulong,
        format: c_int,
        data: [c_long; 5],
    }

    #[repr(C)]
    union XEventRaw {
        type_: c_int,
        key: XKeyEvent,
        button: XButtonEvent,
        motion: XMotionEvent,
        configure: XConfigureEvent,
        client: XClientMessageEvent,
        pad: [c_long; 24],
    }

    #[cfg_attr(target_env = "gnu", link(name = "dl"))]
    unsafe extern "C" {
        fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
        fn poll(fds: *mut PollFd, nfds: c_ulong, timeout: c_int) -> c_int;
    }

    struct X11Api {
        lib: *mut c_void,
        open_display: unsafe extern "C" fn(*const c_char) -> *mut c_void,
        close_display: unsafe extern "C" fn(*mut c_void) -> c_int,
        default_screen: unsafe extern "C" fn(*mut c_void) -> c_int,
        root_window: unsafe extern "C" fn(*mut c_void, c_int) -> c_ulong,
        black_pixel: unsafe extern "C" fn(*mut c_void, c_int) -> c_ulong,
        create_simple_window: unsafe extern "C" fn(
            *mut c_void,
            c_ulong,
            c_int,
            c_int,
            c_uint,
            c_uint,
            c_uint,
            c_ulong,
            c_ulong,
        ) -> c_ulong,
        destroy_window: unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int,
        store_name: unsafe extern "C" fn(*mut c_void, c_ulong, *const c_char) -> c_int,
        select_input: unsafe extern "C" fn(*mut c_void, c_ulong, c_long) -> c_int,
        intern_atom: unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong,
        set_wm_protocols: unsafe extern "C" fn(*mut c_void, c_ulong, *mut c_ulong, c_int) -> c_int,
        map_window: unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int,
        default_gc: unsafe extern "C" fn(*mut c_void, c_int) -> *mut c_void,
        default_visual: unsafe extern "C" fn(*mut c_void, c_int) -> *mut c_void,
        default_depth: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
        create_image: unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            c_uint,
            c_int,
            c_int,
            *mut c_char,
            c_uint,
            c_uint,
            c_int,
            c_int,
        ) -> *mut c_void,
        put_image: unsafe extern "C" fn(
            *mut c_void,
            c_ulong,
            *mut c_void,
            *mut c_void,
            c_int,
            c_int,
            c_int,
            c_int,
            c_uint,
            c_uint,
        ) -> c_int,
        free: unsafe extern "C" fn(*mut c_void) -> c_int,
        pending: unsafe extern "C" fn(*mut c_void) -> c_int,
        next_event: unsafe extern "C" fn(*mut c_void, *mut XEventRaw) -> c_int,
        lookup_keysym: unsafe extern "C" fn(*mut XKeyEvent, c_int) -> c_ulong,
        flush: unsafe extern "C" fn(*mut c_void) -> c_int,
        connection_number: unsafe extern "C" fn(*mut c_void) -> c_int,
    }

    unsafe fn sym<T>(lib: *mut c_void, name: &[u8]) -> Result<T, String> {
        let ptr = unsafe { dlsym(lib, name.as_ptr().cast()) };
        if ptr.is_null() {
            return Err(format!(
                "missing X11 symbol {}",
                String::from_utf8_lossy(name).trim_end_matches('\0')
            ));
        }
        Ok(unsafe { core::mem::transmute_copy(&ptr) })
    }

    impl X11Api {
        fn load() -> Result<Self, String> {
            let lib = unsafe { dlopen(b"libX11.so.6\0".as_ptr().cast(), RTLD_LAZY) };
            if lib.is_null() {
                return Err("libX11.so.6 unavailable".into());
            }
            unsafe {
                Ok(Self {
                    lib,
                    open_display: sym(lib, b"XOpenDisplay\0")?,
                    close_display: sym(lib, b"XCloseDisplay\0")?,
                    default_screen: sym(lib, b"XDefaultScreen\0")?,
                    root_window: sym(lib, b"XRootWindow\0")?,
                    black_pixel: sym(lib, b"XBlackPixel\0")?,
                    create_simple_window: sym(lib, b"XCreateSimpleWindow\0")?,
                    destroy_window: sym(lib, b"XDestroyWindow\0")?,
                    store_name: sym(lib, b"XStoreName\0")?,
                    select_input: sym(lib, b"XSelectInput\0")?,
                    intern_atom: sym(lib, b"XInternAtom\0")?,
                    set_wm_protocols: sym(lib, b"XSetWMProtocols\0")?,
                    map_window: sym(lib, b"XMapWindow\0")?,
                    default_gc: sym(lib, b"XDefaultGC\0")?,
                    default_visual: sym(lib, b"XDefaultVisual\0")?,
                    default_depth: sym(lib, b"XDefaultDepth\0")?,
                    create_image: sym(lib, b"XCreateImage\0")?,
                    put_image: sym(lib, b"XPutImage\0")?,
                    free: sym(lib, b"XFree\0")?,
                    pending: sym(lib, b"XPending\0")?,
                    next_event: sym(lib, b"XNextEvent\0")?,
                    lookup_keysym: sym(lib, b"XLookupKeysym\0")?,
                    flush: sym(lib, b"XFlush\0")?,
                    connection_number: sym(lib, b"XConnectionNumber\0")?,
                })
            }
        }
    }

    impl Drop for X11Api {
        fn drop(&mut self) {
            if !self.lib.is_null() {
                unsafe { dlclose(self.lib) };
            }
        }
    }

    fn map_keysym(sym: c_ulong, shift: bool) -> (Option<OsKey>, Option<char>) {
        let key = match sym {
            0xFF51 => Some(OsKey::Left),
            0xFF52 => Some(OsKey::Up),
            0xFF53 => Some(OsKey::Right),
            0xFF54 => Some(OsKey::Down),
            0xFF09 | 0xFE20 => Some(OsKey::Tab { shift }),
            0xFF0D | 0xFF8D => Some(OsKey::Enter),
            0xFF1B => Some(OsKey::Escape),
            0xFF08 => Some(OsKey::Backspace),
            0x002D => Some(OsKey::Minus),
            0x003D => Some(OsKey::Equals),
            0x005B => Some(OsKey::BracketLeft),
            0x005D => Some(OsKey::BracketRight),
            n if (0xFFBE..=0xFFC9).contains(&n) => Some(OsKey::F((n - 0xFFBE + 1) as u8)),
            _ => None,
        };
        let ch = if (0x0020..=0x007E).contains(&sym) {
            char::from_u32(sym as u32)
        } else {
            None
        };
        (key, ch)
    }

    pub(crate) struct PlatformWindow {
        api: X11Api,
        dpy: *mut c_void,
        screen: c_int,
        win: c_ulong,
        wm_delete: c_ulong,
        width: u32,
        height: u32,
        pixels: Vec<u32>,
    }

    impl PlatformWindow {
        pub(crate) fn open(title: &str, width: u32, height: u32) -> Result<Self, String> {
            let api = X11Api::load()?;
            let dpy = unsafe { (api.open_display)(core::ptr::null()) };
            if dpy.is_null() {
                return Err("cannot open X11 display".into());
            }
            let screen = unsafe { (api.default_screen)(dpy) };
            let root = unsafe { (api.root_window)(dpy, screen) };
            let black = unsafe { (api.black_pixel)(dpy, screen) };
            let w = width.max(1);
            let h = height.max(1);
            let win = unsafe { (api.create_simple_window)(dpy, root, 0, 0, w, h, 0, black, black) };
            let title_c = CString::new(title).unwrap_or_else(|_| CString::new("liuli").unwrap());
            unsafe {
                (api.store_name)(dpy, win, title_c.as_ptr());
                (api.select_input)(
                    dpy,
                    win,
                    EXPOSURE_MASK
                        | KEY_PRESS_MASK
                        | KEY_RELEASE_MASK
                        | BUTTON_PRESS_MASK
                        | BUTTON_RELEASE_MASK
                        | POINTER_MOTION_MASK
                        | STRUCTURE_NOTIFY_MASK,
                );
            }
            let mut wm_delete =
                unsafe { (api.intern_atom)(dpy, b"WM_DELETE_WINDOW\0".as_ptr().cast(), 0) };
            unsafe {
                (api.set_wm_protocols)(dpy, win, &mut wm_delete, 1);
                (api.map_window)(dpy, win);
                (api.flush)(dpy);
            }
            Ok(Self {
                api,
                dpy,
                screen,
                win,
                wm_delete,
                width: w,
                height: h,
                pixels: Vec::new(),
            })
        }

        pub(crate) fn client_size(&self) -> (u32, u32) {
            (self.width, self.height)
        }

        pub(crate) fn set_title(&mut self, title: &str) {
            if let Ok(c) = CString::new(title) {
                unsafe {
                    (self.api.store_name)(self.dpy, self.win, c.as_ptr());
                    (self.api.flush)(self.dpy);
                }
            }
        }

        pub(crate) fn present(&mut self, pixels: &[u32], width: u32, height: u32) {
            if width == 0 || height == 0 || pixels.len() < (width as usize) * (height as usize) {
                return;
            }
            self.pixels.clear();
            self.pixels.extend_from_slice(pixels);
            unsafe {
                let visual = (self.api.default_visual)(self.dpy, self.screen);
                let depth = (self.api.default_depth)(self.dpy, self.screen) as c_uint;
                let gc = (self.api.default_gc)(self.dpy, self.screen);
                let img = (self.api.create_image)(
                    self.dpy,
                    visual,
                    depth,
                    ZPIXMAP,
                    0,
                    self.pixels.as_mut_ptr().cast(),
                    width,
                    height,
                    32,
                    (width * 4) as c_int,
                );
                if !img.is_null() {
                    (self.api.put_image)(self.dpy, self.win, gc, img, 0, 0, 0, 0, width, height);
                    (self.api.free)(img);
                }
                (self.api.flush)(self.dpy);
            }
        }

        pub(crate) fn poll_events(&mut self, out: &mut Vec<OsEvent>) {
            let mut ev = XEventRaw { pad: [0; 24] };
            unsafe {
                while (self.api.pending)(self.dpy) > 0 {
                    (self.api.next_event)(self.dpy, &mut ev);
                    let ty = ev.type_;
                    match ty {
                        EXPOSE => out.push(OsEvent::RedrawRequested),
                        CONFIGURE_NOTIFY => {
                            let c = ev.configure;
                            let w = c.width.max(1) as u32;
                            let h = c.height.max(1) as u32;
                            if w != self.width || h != self.height {
                                self.width = w;
                                self.height = h;
                                out.push(OsEvent::Resized {
                                    width: w,
                                    height: h,
                                });
                            }
                        }
                        BUTTON_PRESS => {
                            let b = ev.button;
                            match b.button {
                                1 => out.push(OsEvent::PointerDown { x: b.x, y: b.y }),
                                3 => out.push(OsEvent::RightDown),
                                4 => out.push(OsEvent::Wheel { detents: 1 }),
                                5 => out.push(OsEvent::Wheel { detents: -1 }),
                                _ => {}
                            }
                        }
                        BUTTON_RELEASE => {
                            let b = ev.button;
                            match b.button {
                                1 => out.push(OsEvent::PointerUp { x: b.x, y: b.y }),
                                3 => out.push(OsEvent::RightUp),
                                _ => {}
                            }
                        }
                        MOTION_NOTIFY => {
                            let m = ev.motion;
                            out.push(OsEvent::PointerMove { x: m.x, y: m.y });
                        }
                        KEY_PRESS => {
                            let mut k = ev.key;
                            let shift = (k.state & 1) != 0;
                            let sym = (self.api.lookup_keysym)(&mut k, if shift { 1 } else { 0 });
                            let (os_key, ch) = map_keysym(sym, shift);
                            if let Some(key) = os_key {
                                out.push(OsEvent::KeyDown(key));
                            }
                            if let Some(c) = ch {
                                out.push(OsEvent::Char(c));
                            }
                        }
                        KEY_RELEASE => {
                            let mut k = ev.key;
                            let shift = (k.state & 1) != 0;
                            let sym = (self.api.lookup_keysym)(&mut k, if shift { 1 } else { 0 });
                            let (os_key, _) = map_keysym(sym, shift);
                            if let Some(key) = os_key {
                                out.push(OsEvent::KeyUp(key));
                            }
                        }
                        CLIENT_MESSAGE => {
                            let cm = ev.client;
                            if cm.data[0] as c_ulong == self.wm_delete {
                                out.push(OsEvent::Closed);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        pub(crate) fn wait_timeout(&mut self, timeout: Option<Duration>) {
            unsafe {
                if (self.api.pending)(self.dpy) > 0 {
                    return;
                }
                let mut pfd = PollFd {
                    fd: (self.api.connection_number)(self.dpy),
                    events: POLLIN,
                    revents: 0,
                };
                let ms = timeout
                    .map(|d| d.as_millis().min(c_int::MAX as u128) as c_int)
                    .unwrap_or(-1);
                poll(&mut pfd, 1, ms);
            }
        }
    }

    impl Drop for PlatformWindow {
        fn drop(&mut self) {
            unsafe {
                (self.api.destroy_window)(self.dpy, self.win);
                (self.api.close_display)(self.dpy);
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::{OsEvent, OsKey};
    use core::ffi::{c_char, c_void};
    use std::ffi::CString;
    use std::time::Duration;

    type Id = *mut c_void;
    type Sel = *mut c_void;
    type Class = *mut c_void;

    const NS_EVENT_MASK_ANY: u64 = u64::MAX;
    const NS_WINDOW_STYLE_MASK: usize = (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3);

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct CGSize {
        width: f64,
        height: f64,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFRunLoopDefaultMode: Id;
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGColorSpaceCreateDeviceRGB() -> Id;
        fn CGColorSpaceRelease(space: Id);
        fn CGDataProviderCreateWithData(
            info: *mut c_void,
            data: *const c_void,
            size: usize,
            release: Option<unsafe extern "C" fn(*mut c_void, *const c_void, usize)>,
        ) -> Id;
        fn CGDataProviderRelease(provider: Id);
        fn CGImageCreate(
            width: usize,
            height: usize,
            bits_per_component: usize,
            bits_per_pixel: usize,
            bytes_per_row: usize,
            space: Id,
            bitmap_info: u32,
            provider: Id,
            decode: *const f64,
            should_interpolate: bool,
            intent: i32,
        ) -> Id;
        fn CGImageRelease(image: Id);
    }
    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> Class;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_msgSend();
    }

    #[inline]
    unsafe fn sel(name: &[u8]) -> Sel {
        unsafe { sel_registerName(name.as_ptr().cast()) }
    }

    #[inline]
    unsafe fn cls(name: &[u8]) -> Class {
        unsafe { objc_getClass(name.as_ptr().cast()) }
    }

    unsafe fn msg_id(obj: Id, s: Sel) -> Id {
        let f: unsafe extern "C" fn(Id, Sel) -> Id =
            unsafe { core::mem::transmute(objc_msgSend as *const c_void) };
        unsafe { f(obj, s) }
    }

    unsafe fn msg_void(obj: Id, s: Sel) {
        let f: unsafe extern "C" fn(Id, Sel) =
            unsafe { core::mem::transmute(objc_msgSend as *const c_void) };
        unsafe { f(obj, s) }
    }

    unsafe fn msg_bool_id(obj: Id, s: Sel, v: bool) {
        let f: unsafe extern "C" fn(Id, Sel, bool) =
            unsafe { core::mem::transmute(objc_msgSend as *const c_void) };
        unsafe { f(obj, s, v) }
    }

    unsafe fn msg_id_id(obj: Id, s: Sel, arg: Id) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, Id) -> Id =
            unsafe { core::mem::transmute(objc_msgSend as *const c_void) };
        unsafe { f(obj, s, arg) }
    }

    unsafe fn msg_set_id(obj: Id, s: Sel, arg: Id) {
        let f: unsafe extern "C" fn(Id, Sel, Id) =
            unsafe { core::mem::transmute(objc_msgSend as *const c_void) };
        unsafe { f(obj, s, arg) }
    }

    unsafe fn ns_string(text: &str) -> Id {
        let c = CString::new(text).unwrap_or_else(|_| CString::new("liuli").unwrap());
        let f: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id =
            unsafe { core::mem::transmute(objc_msgSend as *const c_void) };
        unsafe {
            f(
                cls(b"NSString\0"),
                sel(b"stringWithUTF8String:\0"),
                c.as_ptr(),
            )
        }
    }

    fn map_macos_keycode(code: u16, shift: bool) -> Option<OsKey> {
        Some(match code {
            0x24 => OsKey::Enter,
            0x30 => OsKey::Tab { shift },
            0x33 => OsKey::Backspace,
            0x35 => OsKey::Escape,
            0x18 => OsKey::Equals,
            0x1B => OsKey::Minus,
            0x1E => OsKey::BracketRight,
            0x21 => OsKey::BracketLeft,
            0x7B => OsKey::Left,
            0x7C => OsKey::Right,
            0x7D => OsKey::Down,
            0x7E => OsKey::Up,
            0x7A => OsKey::F(1),
            0x78 => OsKey::F(2),
            0x63 => OsKey::F(3),
            0x76 => OsKey::F(4),
            0x60 => OsKey::F(5),
            0x61 => OsKey::F(6),
            0x65 => OsKey::F(9),
            0x6D => OsKey::F(10),
            0x6F => OsKey::F(12),
            _ => return None,
        })
    }

    pub(crate) struct PlatformWindow {
        app: Id,
        window: Id,
        view: Id,
        width: u32,
        height: u32,
        pixels: Vec<u32>,
    }

    impl PlatformWindow {
        pub(crate) fn open(title: &str, width: u32, height: u32) -> Result<Self, String> {
            unsafe {
                let app = msg_id(cls(b"NSApplication\0"), sel(b"sharedApplication\0"));
                if app.is_null() {
                    return Err("NSApplication unavailable".into());
                }
                let set_policy: unsafe extern "C" fn(Id, Sel, isize) -> bool =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let _ = set_policy(app, sel(b"setActivationPolicy:\0"), 0);
                msg_void(app, sel(b"finishLaunching\0"));

                let w = width.max(1);
                let h = height.max(1);
                let frame = CGRect {
                    origin: CGPoint { x: 80.0, y: 80.0 },
                    size: CGSize {
                        width: w as f64,
                        height: h as f64,
                    },
                };
                let alloc = msg_id(cls(b"NSWindow\0"), sel(b"alloc\0"));
                let init_win: unsafe extern "C" fn(Id, Sel, CGRect, usize, usize, bool) -> Id =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let window = init_win(
                    alloc,
                    sel(b"initWithContentRect:styleMask:backing:defer:\0"),
                    frame,
                    NS_WINDOW_STYLE_MASK,
                    2,
                    false,
                );
                if window.is_null() {
                    return Err("NSWindow initialization failed".into());
                }
                let ns_title = ns_string(title);
                msg_set_id(window, sel(b"setTitle:\0"), ns_title);
                msg_bool_id(window, sel(b"setReleasedWhenClosed:\0"), false);
                let view = msg_id(window, sel(b"contentView\0"));
                msg_bool_id(view, sel(b"setWantsLayer:\0"), true);
                msg_set_id(
                    window,
                    sel(b"makeKeyAndOrderFront:\0"),
                    core::ptr::null_mut(),
                );
                msg_bool_id(app, sel(b"activateIgnoringOtherApps:\0"), true);
                Ok(Self {
                    app,
                    window,
                    view,
                    width: w,
                    height: h,
                    pixels: Vec::new(),
                })
            }
        }

        pub(crate) fn client_size(&self) -> (u32, u32) {
            unsafe {
                let bounds_fn: unsafe extern "C" fn(Id, Sel) -> CGRect =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let r = bounds_fn(self.view, sel(b"bounds\0"));
                (
                    (r.size.width.max(1.0)) as u32,
                    (r.size.height.max(1.0)) as u32,
                )
            }
        }

        pub(crate) fn set_title(&mut self, title: &str) {
            unsafe {
                let ns_title = ns_string(title);
                msg_set_id(self.window, sel(b"setTitle:\0"), ns_title);
            }
        }

        pub(crate) fn present(&mut self, pixels: &[u32], width: u32, height: u32) {
            if width == 0 || height == 0 || pixels.len() < (width as usize) * (height as usize) {
                return;
            }
            self.pixels.clear();
            self.pixels.extend_from_slice(pixels);
            unsafe {
                let cs = CGColorSpaceCreateDeviceRGB();
                let dp = CGDataProviderCreateWithData(
                    core::ptr::null_mut(),
                    self.pixels.as_ptr().cast(),
                    self.pixels.len() * 4,
                    None,
                );
                if !dp.is_null() {
                    // kCGBitmapByteOrder32Little (2 << 12) | kCGImageAlphaNoneSkipFirst (6)
                    let bitmap_info = (2u32 << 12) | 6u32;
                    let img = CGImageCreate(
                        width as usize,
                        height as usize,
                        8,
                        32,
                        (width as usize) * 4,
                        cs,
                        bitmap_info,
                        dp,
                        core::ptr::null(),
                        false,
                        0,
                    );
                    if !img.is_null() {
                        let layer = msg_id(self.view, sel(b"layer\0"));
                        msg_set_id(layer, sel(b"setContents:\0"), img);
                        CGImageRelease(img);
                    }
                    CGDataProviderRelease(dp);
                }
                CGColorSpaceRelease(cs);
            }
        }

        pub(crate) fn poll_events(&mut self, out: &mut Vec<OsEvent>) {
            unsafe {
                let next_fn: unsafe extern "C" fn(Id, Sel, u64, Id, Id, bool) -> Id =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let type_fn: unsafe extern "C" fn(Id, Sel) -> usize =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let loc_fn: unsafe extern "C" fn(Id, Sel) -> CGPoint =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let key_fn: unsafe extern "C" fn(Id, Sel) -> u16 =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let mods_fn: unsafe extern "C" fn(Id, Sel) -> usize =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let delta_fn: unsafe extern "C" fn(Id, Sel) -> f64 =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let utf8_fn: unsafe extern "C" fn(Id, Sel) -> *const c_char =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let is_vis: unsafe extern "C" fn(Id, Sel) -> bool =
                    core::mem::transmute(objc_msgSend as *const c_void);

                loop {
                    let ev = next_fn(
                        self.app,
                        sel(b"nextEventMatchingMask:untilDate:inMode:dequeue:\0"),
                        NS_EVENT_MASK_ANY,
                        core::ptr::null_mut(),
                        kCFRunLoopDefaultMode,
                        true,
                    );
                    if ev.is_null() {
                        break;
                    }
                    let ty = type_fn(ev, sel(b"type\0"));
                    let (w, h) = self.client_size();
                    if w != self.width || h != self.height {
                        self.width = w;
                        self.height = h;
                        out.push(OsEvent::Resized {
                            width: w,
                            height: h,
                        });
                    }
                    let pt_to_client = |pt: CGPoint| -> (i32, i32) {
                        (pt.x.round() as i32, (h as f64 - pt.y).round() as i32)
                    };
                    match ty {
                        1 => {
                            let (x, y) = pt_to_client(loc_fn(ev, sel(b"locationInWindow\0")));
                            out.push(OsEvent::PointerDown { x, y });
                        }
                        2 => {
                            let (x, y) = pt_to_client(loc_fn(ev, sel(b"locationInWindow\0")));
                            out.push(OsEvent::PointerUp { x, y });
                        }
                        3 => out.push(OsEvent::RightDown),
                        4 => out.push(OsEvent::RightUp),
                        5 | 6 => {
                            let (x, y) = pt_to_client(loc_fn(ev, sel(b"locationInWindow\0")));
                            out.push(OsEvent::PointerMove { x, y });
                        }
                        10 => {
                            let shift = (mods_fn(ev, sel(b"modifierFlags\0")) & (1 << 17)) != 0;
                            if let Some(k) = map_macos_keycode(key_fn(ev, sel(b"keyCode\0")), shift)
                            {
                                out.push(OsEvent::KeyDown(k));
                            }
                            let chars = msg_id(ev, sel(b"characters\0"));
                            let cstr = utf8_fn(chars, sel(b"UTF8String\0"));
                            if !cstr.is_null()
                                && let Ok(s) = std::ffi::CStr::from_ptr(cstr).to_str()
                            {
                                for ch in s.chars() {
                                    if ch >= ' ' {
                                        out.push(OsEvent::Char(ch));
                                    }
                                }
                            }
                        }
                        11 => {
                            let shift = (mods_fn(ev, sel(b"modifierFlags\0")) & (1 << 17)) != 0;
                            if let Some(k) = map_macos_keycode(key_fn(ev, sel(b"keyCode\0")), shift)
                            {
                                out.push(OsEvent::KeyUp(k));
                            }
                        }
                        22 => {
                            let dy = delta_fn(ev, sel(b"scrollingDeltaY\0"));
                            if dy.abs() >= 0.5 {
                                out.push(OsEvent::Wheel {
                                    detents: dy.signum() as i16,
                                });
                            }
                        }
                        _ => {}
                    }
                    msg_set_id(self.app, sel(b"sendEvent:\0"), ev);
                }
                if !is_vis(self.window, sel(b"isVisible\0")) {
                    out.push(OsEvent::Closed);
                }
            }
        }

        pub(crate) fn wait_timeout(&mut self, timeout: Option<Duration>) {
            unsafe {
                let secs = timeout.map(|d| d.as_secs_f64()).unwrap_or(60.0);
                let date_fn: unsafe extern "C" fn(Id, Sel, f64) -> Id =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let date = date_fn(
                    cls(b"NSDate\0"),
                    sel(b"dateWithTimeIntervalSinceNow:\0"),
                    secs,
                );
                let next_fn: unsafe extern "C" fn(Id, Sel, u64, Id, Id, bool) -> Id =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let _ = next_fn(
                    self.app,
                    sel(b"nextEventMatchingMask:untilDate:inMode:dequeue:\0"),
                    NS_EVENT_MASK_ANY,
                    date,
                    kCFRunLoopDefaultMode,
                    false,
                );
            }
        }
    }

    impl Drop for PlatformWindow {
        fn drop(&mut self) {
            unsafe {
                msg_void(self.window, sel(b"close\0"));
            }
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
mod imp {
    use super::OsEvent;
    use std::time::Duration;

    pub(crate) struct PlatformWindow;

    impl PlatformWindow {
        pub(crate) fn open(_: &str, _: u32, _: u32) -> Result<Self, String> {
            Err("native window backend is not supported on this target".into())
        }
        pub(crate) fn client_size(&self) -> (u32, u32) {
            (0, 0)
        }
        pub(crate) fn set_title(&mut self, _: &str) {}
        pub(crate) fn present(&mut self, _: &[u32], _: u32, _: u32) {}
        pub(crate) fn poll_events(&mut self, _: &mut Vec<OsEvent>) {}
        pub(crate) fn wait_timeout(&mut self, _: Option<Duration>) {}
    }
}
