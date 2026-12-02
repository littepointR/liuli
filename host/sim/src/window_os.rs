use std::time::Duration;

#[allow(dead_code)]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum OsKey {
    Up,
    Down,
    Left,
    Right,
    Tab { shift: bool },
    Enter,
    Space,
    Escape,
    Backspace,
    Minus,
    Equals,
    BracketLeft,
    BracketRight,
    F(u8),
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub(crate) struct ImeRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[allow(dead_code)]
#[derive(Clone, Eq, PartialEq, Debug)]
pub(crate) enum OsEvent {
    PointerDown {
        x: i32,
        y: i32,
    },
    PointerMove {
        x: i32,
        y: i32,
    },
    PointerUp {
        x: i32,
        y: i32,
    },
    PointerCaptureLost,
    RightDown,
    RightUp,
    Wheel {
        x: Option<i32>,
        y: Option<i32>,
        dx: i32,
        dy: i32,
    },
    KeyDown {
        key: OsKey,
        repeat: bool,
    },
    KeyUp(OsKey),
    Char(char),
    DirectText(String),
    ImeStart,
    ImePreedit(String),
    ImeCommit(String),
    ImeCancel,
    Paste(String),
    FocusLost,
    Resized {
        width: u32,
        height: u32,
    },
    RedrawRequested,
    Closed,
}

#[inline]
pub(crate) fn is_text_input_char(ch: char) -> bool {
    !ch.is_control() && !('\u{E000}'..='\u{F8FF}').contains(&ch)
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

    pub(crate) fn dpi_scale(&self) -> u32 {
        self.inner.dpi_scale()
    }

    pub(crate) fn set_title(&mut self, title: &str) {
        self.inner.set_title(title);
    }

    pub(crate) fn set_text_input_enabled(&mut self, enabled: bool) {
        self.inner.set_text_input_enabled(enabled);
    }

    pub(crate) fn set_ime_area(&mut self, area: Option<ImeRect>) {
        self.inner.set_ime_area(area);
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
    use super::{ImeRect, OsEvent, OsKey, is_text_input_char};
    use core::ffi::{c_char, c_void};
    use std::sync::Once;
    use std::time::Duration;

    type Hwnd = isize;
    type Hdc = isize;
    type Hinstance = isize;
    type Hmodule = isize;
    type Himc = isize;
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
    const CF_UNICODETEXT: u32 = 13;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
    const SIZE_MINIMIZED: Wparam = 1;
    const GCS_COMPSTR: u32 = 0x0008;
    const GCS_RESULTSTR: u32 = 0x0800;
    const CFS_POINT: u32 = 0x0002;
    const CFS_EXCLUDE: u32 = 0x0080;
    const IACE_DEFAULT: u32 = 0x0010;

    const WM_DESTROY: u32 = 0x0002;
    const WM_SIZE: u32 = 0x0005;
    const WM_KILLFOCUS: u32 = 0x0008;
    const WM_PAINT: u32 = 0x000F;
    const WM_CLOSE: u32 = 0x0010;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_GETMINMAXINFO: u32 = 0x0024;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_KEYUP: u32 = 0x0101;
    const WM_CHAR: u32 = 0x0102;
    const WM_SYSKEYDOWN: u32 = 0x0104;
    const WM_SYSKEYUP: u32 = 0x0105;
    const WM_IME_STARTCOMPOSITION: u32 = 0x010D;
    const WM_IME_ENDCOMPOSITION: u32 = 0x010E;
    const WM_IME_COMPOSITION: u32 = 0x010F;
    const WM_MOUSEMOVE: u32 = 0x0200;
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_RBUTTONDOWN: u32 = 0x0204;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_MOUSEWHEEL: u32 = 0x020A;
    const WM_CAPTURECHANGED: u32 = 0x0215;
    const WM_DPICHANGED: u32 = 0x02E0;

    const VK_BACK: usize = 0x08;
    const VK_TAB: usize = 0x09;
    const VK_RETURN: usize = 0x0D;
    const VK_SHIFT: i32 = 0x10;
    const VK_CONTROL: i32 = 0x11;
    const VK_MENU: i32 = 0x12;
    const VK_ESCAPE: usize = 0x1B;
    const VK_SPACE: usize = 0x20;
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
    const VK_PROCESSKEY: usize = 0xE5;

    #[repr(C)]
    #[derive(Default, Copy, Clone)]
    struct PointW {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Default, Copy, Clone)]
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
    struct MinMaxInfo {
        pt_reserved: PointW,
        pt_max_size: PointW,
        pt_max_position: PointW,
        pt_min_track_size: PointW,
        pt_max_track_size: PointW,
    }

    #[repr(C)]
    struct CompositionForm {
        dw_style: u32,
        pt_current_pos: PointW,
        rc_area: RectW,
    }

    #[repr(C)]
    struct CandidateForm {
        dw_index: u32,
        dw_style: u32,
        pt_current_pos: PointW,
        rc_area: RectW,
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
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> Hmodule;
        fn FreeLibrary(h_lib_module: Hmodule) -> i32;
        fn GetProcAddress(h_module: Hmodule, lp_proc_name: *const c_char) -> *const c_void;
        fn GlobalLock(h_mem: isize) -> *const c_void;
        fn GlobalUnlock(h_mem: isize) -> i32;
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
        fn SetWindowPos(
            hwnd: Hwnd,
            hwnd_insert_after: Hwnd,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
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
        fn GetCapture() -> Hwnd;
        fn ReleaseCapture() -> i32;
        fn GetKeyState(n_virt_key: i32) -> i16;
        fn SetWindowLongPtrW(hwnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: Hwnd, n_index: i32) -> isize;
        fn OpenClipboard(hwnd_new_owner: Hwnd) -> i32;
        fn GetClipboardData(u_format: u32) -> isize;
        fn CloseClipboard() -> i32;
    }

    struct WinDpiApi {
        set_process_dpi_awareness_context: Option<unsafe extern "system" fn(isize) -> i32>,
        get_dpi_for_window: Option<unsafe extern "system" fn(Hwnd) -> u32>,
        adjust_window_rect_ex_for_dpi:
            Option<unsafe extern "system" fn(*mut RectW, u32, i32, u32, u32) -> i32>,
    }

    unsafe fn proc_opt<T: Copy>(module: Hmodule, name: &[u8]) -> Option<T> {
        if module == 0 {
            return None;
        }
        let ptr = unsafe { GetProcAddress(module, name.as_ptr().cast()) };
        if ptr.is_null() {
            None
        } else {
            Some(unsafe { core::mem::transmute_copy(&ptr) })
        }
    }

    impl WinDpiApi {
        fn load() -> Self {
            let user32_name = utf16_z("user32.dll");
            let user32 = unsafe { GetModuleHandleW(user32_name.as_ptr()) };
            unsafe {
                Self {
                    set_process_dpi_awareness_context: proc_opt(
                        user32,
                        b"SetProcessDpiAwarenessContext\0",
                    ),
                    get_dpi_for_window: proc_opt(user32, b"GetDpiForWindow\0"),
                    adjust_window_rect_ex_for_dpi: proc_opt(user32, b"AdjustWindowRectExForDpi\0"),
                }
            }
        }
    }

    struct ImmApi {
        lib: Hmodule,
        get_context: unsafe extern "system" fn(Hwnd) -> Himc,
        release_context: unsafe extern "system" fn(Hwnd, Himc) -> i32,
        get_composition_string: unsafe extern "system" fn(Himc, u32, *mut c_void, u32) -> i32,
        set_composition_window: unsafe extern "system" fn(Himc, *const CompositionForm) -> i32,
        set_candidate_window: unsafe extern "system" fn(Himc, *const CandidateForm) -> i32,
        associate_context_ex: Option<unsafe extern "system" fn(Hwnd, Himc, u32) -> i32>,
    }

    impl ImmApi {
        fn load() -> Option<Self> {
            let dll = utf16_z("imm32.dll");
            let lib = unsafe { LoadLibraryW(dll.as_ptr()) };
            if lib == 0 {
                return None;
            }
            unsafe {
                let (Some(get_context), Some(release_context), Some(get_composition_string)) = (
                    proc_opt(lib, b"ImmGetContext\0"),
                    proc_opt(lib, b"ImmReleaseContext\0"),
                    proc_opt(lib, b"ImmGetCompositionStringW\0"),
                ) else {
                    FreeLibrary(lib);
                    return None;
                };
                let (Some(set_composition_window), Some(set_candidate_window)) = (
                    proc_opt(lib, b"ImmSetCompositionWindow\0"),
                    proc_opt(lib, b"ImmSetCandidateWindow\0"),
                ) else {
                    FreeLibrary(lib);
                    return None;
                };
                Some(Self {
                    lib,
                    get_context,
                    release_context,
                    get_composition_string,
                    set_composition_window,
                    set_candidate_window,
                    associate_context_ex: proc_opt(lib, b"ImmAssociateContextEx\0"),
                })
            }
        }
    }

    impl Drop for ImmApi {
        fn drop(&mut self) {
            if self.lib != 0 {
                unsafe { FreeLibrary(self.lib) };
            }
        }
    }

    struct WinState {
        client_w: u32,
        client_h: u32,
        dpi_scale: u32,
        buf_w: u32,
        buf_h: u32,
        pixels: Vec<u32>,
        events: Vec<OsEvent>,
        wheel_accum: i32,
        high_surrogate: u16,
        text_input_enabled: bool,
        ime_composing: bool,
        ime_area: Option<ImeRect>,
        imm: Option<ImmApi>,
    }

    fn utf16_z(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(core::iter::once(0)).collect()
    }

    fn class_name() -> Vec<u16> {
        utf16_z("liuli_sim_window")
    }

    #[inline]
    fn dpi_to_scale(dpi: u32) -> u32 {
        dpi.saturating_add(48).saturating_div(96).max(1)
    }

    fn read_imm_string(imm: &ImmApi, himc: Himc, index: u32) -> String {
        let byte_len =
            unsafe { (imm.get_composition_string)(himc, index, core::ptr::null_mut(), 0) };
        if byte_len <= 0 {
            return String::new();
        }
        let unit_count = (byte_len as usize) / 2;
        let mut buf = vec![0u16; unit_count];
        let copied = unsafe {
            (imm.get_composition_string)(himc, index, buf.as_mut_ptr().cast(), byte_len as u32)
        };
        if copied <= 0 {
            return String::new();
        }
        let len = ((copied as usize) / 2).min(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    fn apply_imm_area(imm: &ImmApi, hwnd: Hwnd, area: Option<ImeRect>) {
        let Some(r) = area else {
            return;
        };
        let himc = unsafe { (imm.get_context)(hwnd) };
        if himc == 0 {
            return;
        }
        let anchor_x = r.x;
        let anchor_y = r.y.saturating_add(r.h as i32);
        let rc = RectW {
            left: r.x,
            top: r.y,
            right: r.x.saturating_add(r.w as i32),
            bottom: anchor_y,
        };
        let comp = CompositionForm {
            dw_style: CFS_POINT,
            pt_current_pos: PointW {
                x: anchor_x,
                y: anchor_y,
            },
            rc_area: rc,
        };
        let cand = CandidateForm {
            dw_index: 0,
            dw_style: CFS_EXCLUDE,
            pt_current_pos: PointW {
                x: anchor_x,
                y: anchor_y,
            },
            rc_area: rc,
        };
        unsafe {
            (imm.set_composition_window)(himc, &comp);
            (imm.set_candidate_window)(himc, &cand);
            (imm.release_context)(hwnd, himc);
        }
    }

    fn read_clipboard_text(hwnd: Hwnd) -> Option<String> {
        unsafe {
            if OpenClipboard(hwnd) == 0 {
                return None;
            }
            let handle = GetClipboardData(CF_UNICODETEXT);
            let mut result = None;
            if handle != 0 {
                let ptr = GlobalLock(handle) as *const u16;
                if !ptr.is_null() {
                    let mut len = 0usize;
                    while *ptr.add(len) != 0 && len < 16384 {
                        len += 1;
                    }
                    let slice = core::slice::from_raw_parts(ptr, len);
                    result = Some(String::from_utf16_lossy(slice));
                    GlobalUnlock(handle);
                }
            }
            CloseClipboard();
            result
        }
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
            VK_SPACE => OsKey::Space,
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
            WM_GETMINMAXINFO => {
                let info = unsafe { &mut *(l_param as *mut MinMaxInfo) };
                let s = state.dpi_scale.max(1) as i32;
                info.pt_min_track_size.x = 320 * s;
                info.pt_min_track_size.y = 240 * s;
                0
            }
            WM_DPICHANGED => {
                let dpi = (w_param & 0xFFFF) as u32;
                if dpi > 0 {
                    state.dpi_scale = dpi_to_scale(dpi);
                }
                let r = unsafe { &*(l_param as *const RectW) };
                unsafe {
                    SetWindowPos(
                        hwnd,
                        0,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                state.events.push(OsEvent::RedrawRequested);
                0
            }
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
                if w_param != SIZE_MINIMIZED {
                    let width = ((l_param as usize) & 0xFFFF) as u32;
                    let height = (((l_param as usize) >> 16) & 0xFFFF) as u32;
                    if width > 0 && height > 0 {
                        state.client_w = width;
                        state.client_h = height;
                        state.events.push(OsEvent::Resized { width, height });
                    }
                }
                0
            }
            WM_KILLFOCUS => {
                state.ime_composing = false;
                state.high_surrogate = 0;
                state.events.push(OsEvent::FocusLost);
                0
            }
            WM_CAPTURECHANGED => {
                state.events.push(OsEvent::PointerCaptureLost);
                0
            }
            WM_LBUTTONDOWN => {
                let (x, y) = xy_lparam(l_param);
                state.events.push(OsEvent::PointerDown { x, y });
                unsafe { SetCapture(hwnd) };
                0
            }
            WM_MOUSEMOVE => {
                let (x, y) = xy_lparam(l_param);
                state.events.push(OsEvent::PointerMove { x, y });
                0
            }
            WM_LBUTTONUP => {
                let (x, y) = xy_lparam(l_param);
                state.events.push(OsEvent::PointerUp { x, y });
                // ReleaseCapture can synchronously reenter with WM_CAPTURECHANGED.
                if unsafe { GetCapture() } == hwnd {
                    unsafe { ReleaseCapture() };
                }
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
                let detents = state.wheel_accum / 120;
                if detents != 0 {
                    state.wheel_accum -= detents * 120;
                    state.events.push(OsEvent::Wheel {
                        x: None,
                        y: None,
                        dx: 0,
                        dy: -detents * 36,
                    });
                }
                0
            }
            WM_IME_STARTCOMPOSITION => {
                if state.text_input_enabled
                    && let Some(imm) = state.imm.as_ref()
                {
                    state.ime_composing = true;
                    state.events.push(OsEvent::ImeStart);
                    apply_imm_area(imm, hwnd, state.ime_area);
                    return 0;
                }
                unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
            }
            WM_IME_COMPOSITION => {
                if state.text_input_enabled
                    && let Some(imm) = state.imm.as_ref()
                {
                    let flags = l_param as u32;
                    let himc = unsafe { (imm.get_context)(hwnd) };
                    if himc != 0 {
                        if (flags & GCS_RESULTSTR) != 0 {
                            let s = read_imm_string(imm, himc, GCS_RESULTSTR);
                            if !s.is_empty() {
                                state.events.push(OsEvent::ImeCommit(s));
                            }
                            if (flags & GCS_COMPSTR) == 0 {
                                state.ime_composing = false;
                            }
                        }
                        if (flags & GCS_COMPSTR) != 0 {
                            let s = read_imm_string(imm, himc, GCS_COMPSTR);
                            state.ime_composing = !s.is_empty();
                            state.events.push(OsEvent::ImePreedit(s));
                        }
                        unsafe { (imm.release_context)(hwnd, himc) };
                        return 0;
                    }
                }
                unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
            }
            WM_IME_ENDCOMPOSITION => {
                if state.text_input_enabled && state.imm.is_some() {
                    state.ime_composing = false;
                    state.events.push(OsEvent::ImeCancel);
                    return 0;
                }
                unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if w_param == VK_PROCESSKEY || state.ime_composing {
                    return unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) };
                }
                let ctrl = unsafe { GetKeyState(VK_CONTROL) } < 0;
                let alt = unsafe { GetKeyState(VK_MENU) } < 0;
                let shift = unsafe { GetKeyState(VK_SHIFT) } < 0;
                let repeat = (l_param & (1 << 30)) != 0;
                if ctrl && !alt && w_param == b'V' as usize {
                    if !repeat && let Some(text) = read_clipboard_text(hwnd) {
                        state.events.push(OsEvent::Paste(text));
                    }
                    return 0;
                }
                if !ctrl
                    && !alt
                    && let Some(key) = map_vk(w_param, shift)
                {
                    state.events.push(OsEvent::KeyDown { key, repeat });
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
                let ctrl = unsafe { GetKeyState(VK_CONTROL) } < 0;
                let alt = unsafe { GetKeyState(VK_MENU) } < 0;
                if ctrl && !alt {
                    state.high_surrogate = 0;
                    return 0;
                }
                let unit = (w_param & 0xFFFF) as u16;
                if (0xD800..=0xDBFF).contains(&unit) {
                    state.high_surrogate = unit;
                } else if (0xDC00..=0xDFFF).contains(&unit) {
                    let hi = state.high_surrogate;
                    state.high_surrogate = 0;
                    if (0xD800..=0xDBFF).contains(&hi) {
                        let cp =
                            0x10000 + ((u32::from(hi - 0xD800) << 10) | u32::from(unit - 0xDC00));
                        if let Some(ch) = char::from_u32(cp)
                            && is_text_input_char(ch)
                        {
                            state.events.push(OsEvent::Char(ch));
                        }
                    }
                } else {
                    state.high_surrogate = 0;
                    if unit >= 0x20
                        && unit != 0x7F
                        && let Some(ch) = char::from_u32(u32::from(unit))
                        && is_text_input_char(ch)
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
            let dpi_api = WinDpiApi::load();
            let h_instance = unsafe { GetModuleHandleW(core::ptr::null()) };
            let cls = class_name();
            INIT_CLASS.call_once(|| unsafe {
                let ok = dpi_api
                    .set_process_dpi_awareness_context
                    .is_some_and(|f| f(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) != 0);
                if !ok {
                    let _ = SetProcessDPIAware();
                }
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

            let base_w = width.max(1);
            let base_h = height.max(1);
            let mut rect = RectW {
                left: 0,
                top: 0,
                right: base_w as i32,
                bottom: base_h as i32,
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
            let dpi = dpi_api
                .get_dpi_for_window
                .map_or(96, |f| unsafe { f(hwnd) }.max(96));
            let dpi_scale = dpi_to_scale(dpi);
            if dpi > 96 {
                let mut scaled = RectW {
                    left: 0,
                    top: 0,
                    right: ((u64::from(base_w) * u64::from(dpi) + 48) / 96) as i32,
                    bottom: ((u64::from(base_h) * u64::from(dpi) + 48) / 96) as i32,
                };
                unsafe {
                    if let Some(adj) = dpi_api.adjust_window_rect_ex_for_dpi {
                        adj(&mut scaled, WS_OVERLAPPEDWINDOW, 0, 0, dpi);
                    } else {
                        AdjustWindowRectEx(&mut scaled, WS_OVERLAPPEDWINDOW, 0, 0);
                    }
                    SetWindowPos(
                        hwnd,
                        0,
                        0,
                        0,
                        scaled.right - scaled.left,
                        scaled.bottom - scaled.top,
                        0x0002 /* SWP_NOMOVE */ | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
            let mut cr = RectW::default();
            unsafe {
                GetClientRect(hwnd, &mut cr);
            }
            let imm = ImmApi::load();
            if let Some(imm_ref) = imm.as_ref()
                && let Some(assoc) = imm_ref.associate_context_ex
            {
                unsafe {
                    assoc(hwnd, 0, 0);
                }
            }
            let state = Box::into_raw(Box::new(WinState {
                client_w: (cr.right - cr.left).max(1) as u32,
                client_h: (cr.bottom - cr.top).max(1) as u32,
                dpi_scale,
                buf_w: 0,
                buf_h: 0,
                pixels: Vec::new(),
                events: Vec::new(),
                wheel_accum: 0,
                high_surrogate: 0,
                text_input_enabled: false,
                ime_composing: false,
                ime_area: None,
                imm,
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

        pub(crate) fn dpi_scale(&self) -> u32 {
            let s = unsafe { &*self.state };
            s.dpi_scale.max(1)
        }

        pub(crate) fn set_title(&mut self, title: &str) {
            let title_w = utf16_z(title);
            unsafe {
                SetWindowTextW(self.hwnd, title_w.as_ptr());
            }
        }

        pub(crate) fn set_text_input_enabled(&mut self, enabled: bool) {
            let s = unsafe { &mut *self.state };
            if s.text_input_enabled == enabled {
                return;
            }
            s.text_input_enabled = enabled;
            if !enabled {
                s.ime_composing = false;
            }
            if let Some(imm) = s.imm.as_ref()
                && let Some(assoc) = imm.associate_context_ex
            {
                unsafe {
                    assoc(self.hwnd, 0, if enabled { IACE_DEFAULT } else { 0 });
                }
            }
        }

        pub(crate) fn set_ime_area(&mut self, area: Option<ImeRect>) {
            let s = unsafe { &mut *self.state };
            s.ime_area = area;
            if s.text_input_enabled
                && let Some(imm) = s.imm.as_ref()
            {
                apply_imm_area(imm, self.hwnd, area);
            }
        }

        pub(crate) fn present(&mut self, pixels: &[u32], width: u32, height: u32) {
            let s = unsafe { &mut *self.state };
            s.buf_w = width;
            s.buf_h = height;
            s.pixels.clear();
            s.pixels.extend(pixels.iter().map(|&p| p | 0xFF00_0000));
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
                let mut msg = MsgW::default();
                while PeekMessageW(&mut msg, self.hwnd, 0, 0, PM_REMOVE) != 0 {}
                DestroyWindow(self.hwnd);
                drop(Box::from_raw(self.state));
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{ImeRect, OsEvent, OsKey, is_text_input_char};
    use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
    use std::ffi::CString;
    use std::time::Duration;

    const RTLD_LAZY: c_int = 1;
    const ZPIXMAP: c_int = 2;
    const POLLIN: i16 = 0x0001;
    const LC_CTYPE: c_int = 0;

    const EXPOSURE_MASK: c_long = 1 << 15;
    const KEY_PRESS_MASK: c_long = 1 << 0;
    const KEY_RELEASE_MASK: c_long = 1 << 1;
    const BUTTON_PRESS_MASK: c_long = 1 << 2;
    const BUTTON_RELEASE_MASK: c_long = 1 << 3;
    const POINTER_MOTION_MASK: c_long = 1 << 6;
    const STRUCTURE_NOTIFY_MASK: c_long = 1 << 17;
    const FOCUS_CHANGE_MASK: c_long = 1 << 21;

    const KEY_PRESS: c_int = 2;
    const KEY_RELEASE: c_int = 3;
    const BUTTON_PRESS: c_int = 4;
    const BUTTON_RELEASE: c_int = 5;
    const MOTION_NOTIFY: c_int = 6;
    const FOCUS_IN: c_int = 9;
    const FOCUS_OUT: c_int = 10;
    const EXPOSE: c_int = 12;
    const CONFIGURE_NOTIFY: c_int = 22;
    const SELECTION_NOTIFY: c_int = 31;
    const CLIENT_MESSAGE: c_int = 33;

    const P_MIN_SIZE: c_long = 1 << 4;
    const QUEUED_AFTER_READING: c_int = 1;
    const XIM_PREEDIT_NOTHING: c_long = 0x0008;
    const XIM_STATUS_NOTHING: c_long = 0x0400;

    #[repr(C)]
    struct PollFd {
        fd: c_int,
        events: i16,
        revents: i16,
    }

    #[repr(C)]
    #[derive(Default)]
    struct XSizeHints {
        flags: c_long,
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
        min_width: c_int,
        min_height: c_int,
        max_width: c_int,
        max_height: c_int,
        width_inc: c_int,
        height_inc: c_int,
        min_aspect_x: c_int,
        min_aspect_y: c_int,
        max_aspect_x: c_int,
        max_aspect_y: c_int,
        base_width: c_int,
        base_height: c_int,
        win_gravity: c_int,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct XPoint {
        x: i16,
        y: i16,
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
    struct XSelectionEvent {
        type_: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut c_void,
        requestor: c_ulong,
        selection: c_ulong,
        target: c_ulong,
        property: c_ulong,
        time: c_ulong,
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
        selection: XSelectionEvent,
        client: XClientMessageEvent,
        pad: [c_long; 24],
    }

    #[cfg_attr(target_env = "gnu", link(name = "dl"))]
    unsafe extern "C" {
        fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
        fn poll(fds: *mut PollFd, nfds: c_ulong, timeout: c_int) -> c_int;
        fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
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
        set_wm_normal_hints: unsafe extern "C" fn(*mut c_void, c_ulong, *mut XSizeHints),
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
        lookup_string: unsafe extern "C" fn(
            *mut XKeyEvent,
            *mut c_char,
            c_int,
            *mut c_ulong,
            *mut c_void,
        ) -> c_int,
        convert_selection:
            unsafe extern "C" fn(*mut c_void, c_ulong, c_ulong, c_ulong, c_ulong, c_ulong) -> c_int,
        get_window_property: unsafe extern "C" fn(
            *mut c_void,
            c_ulong,
            c_ulong,
            c_long,
            c_long,
            c_int,
            c_ulong,
            *mut c_ulong,
            *mut c_int,
            *mut c_ulong,
            *mut c_ulong,
            *mut *mut u8,
        ) -> c_int,
        flush: unsafe extern "C" fn(*mut c_void) -> c_int,
        connection_number: unsafe extern "C" fn(*mut c_void) -> c_int,
        set_locale_modifiers: Option<unsafe extern "C" fn(*const c_char) -> *mut c_char>,
        open_im: Option<
            unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_char, *mut c_char) -> *mut c_void,
        >,
        close_im: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
        create_ic: Option<unsafe extern "C" fn(*mut c_void, ...) -> *mut c_void>,
        destroy_ic: Option<unsafe extern "C" fn(*mut c_void)>,
        set_ic_focus: Option<unsafe extern "C" fn(*mut c_void)>,
        unset_ic_focus: Option<unsafe extern "C" fn(*mut c_void)>,
        filter_event: Option<unsafe extern "C" fn(*mut XEventRaw, c_ulong) -> c_int>,
        utf8_lookup_string: Option<
            unsafe extern "C" fn(
                *mut c_void,
                *mut XKeyEvent,
                *mut c_char,
                c_int,
                *mut c_ulong,
                *mut c_int,
            ) -> c_int,
        >,
        va_create_nested_list: Option<unsafe extern "C" fn(c_int, ...) -> *mut c_void>,
        set_ic_values: Option<unsafe extern "C" fn(*mut c_void, ...) -> *mut c_char>,
        xkb_set_detectable_auto_repeat:
            Option<unsafe extern "C" fn(*mut c_void, c_int, *mut c_int) -> c_int>,
        events_queued: Option<unsafe extern "C" fn(*mut c_void, c_int) -> c_int>,
        peek_event: Option<unsafe extern "C" fn(*mut c_void, *mut XEventRaw) -> c_int>,
        resource_manager_string: Option<unsafe extern "C" fn(*mut c_void) -> *const c_char>,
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

    unsafe fn opt_sym<T>(lib: *mut c_void, name: &[u8]) -> Option<T> {
        let ptr = unsafe { dlsym(lib, name.as_ptr().cast()) };
        if ptr.is_null() {
            None
        } else {
            Some(unsafe { core::mem::transmute_copy(&ptr) })
        }
    }

    impl X11Api {
        fn load() -> Result<Self, String> {
            let mut lib = unsafe { dlopen(b"libX11.so.6\0".as_ptr().cast(), RTLD_LAZY) };
            if lib.is_null() {
                lib = unsafe { dlopen(b"libX11.so\0".as_ptr().cast(), RTLD_LAZY) };
            }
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
                    set_wm_normal_hints: sym(lib, b"XSetWMNormalHints\0")?,
                    map_window: sym(lib, b"XMapWindow\0")?,
                    default_gc: sym(lib, b"XDefaultGC\0")?,
                    default_visual: sym(lib, b"XDefaultVisual\0")?,
                    default_depth: sym(lib, b"XDefaultDepth\0")?,
                    create_image: sym(lib, b"XCreateImage\0")?,
                    put_image: sym(lib, b"XPutImage\0")?,
                    free: sym(lib, b"XFree\0")?,
                    pending: sym(lib, b"XPending\0")?,
                    next_event: sym(lib, b"XNextEvent\0")?,
                    lookup_string: sym(lib, b"XLookupString\0")?,
                    convert_selection: sym(lib, b"XConvertSelection\0")?,
                    get_window_property: sym(lib, b"XGetWindowProperty\0")?,
                    flush: sym(lib, b"XFlush\0")?,
                    connection_number: sym(lib, b"XConnectionNumber\0")?,
                    set_locale_modifiers: opt_sym(lib, b"XSetLocaleModifiers\0"),
                    open_im: opt_sym(lib, b"XOpenIM\0"),
                    close_im: opt_sym(lib, b"XCloseIM\0"),
                    create_ic: opt_sym(lib, b"XCreateIC\0"),
                    destroy_ic: opt_sym(lib, b"XDestroyIC\0"),
                    set_ic_focus: opt_sym(lib, b"XSetICFocus\0"),
                    unset_ic_focus: opt_sym(lib, b"XUnsetICFocus\0"),
                    filter_event: opt_sym(lib, b"XFilterEvent\0"),
                    utf8_lookup_string: opt_sym(lib, b"Xutf8LookupString\0"),
                    va_create_nested_list: opt_sym(lib, b"XVaCreateNestedList\0"),
                    set_ic_values: opt_sym(lib, b"XSetICValues\0"),
                    xkb_set_detectable_auto_repeat: opt_sym(lib, b"XkbSetDetectableAutoRepeat\0"),
                    events_queued: opt_sym(lib, b"XEventsQueued\0"),
                    peek_event: opt_sym(lib, b"XPeekEvent\0"),
                    resource_manager_string: opt_sym(lib, b"XResourceManagerString\0"),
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

    fn map_keysym(sym: c_ulong, shift: bool) -> Option<OsKey> {
        Some(match sym {
            0xFF51 => OsKey::Left,
            0xFF52 => OsKey::Up,
            0xFF53 => OsKey::Right,
            0xFF54 => OsKey::Down,
            0xFF09 | 0xFE20 => OsKey::Tab { shift },
            0xFF0D | 0xFF8D => OsKey::Enter,
            0x0020 => OsKey::Space,
            0xFF1B => OsKey::Escape,
            0xFF08 => OsKey::Backspace,
            0x002D => OsKey::Minus,
            0x003D => OsKey::Equals,
            0x005B => OsKey::BracketLeft,
            0x005D => OsKey::BracketRight,
            n if (0xFFBE..=0xFFC9).contains(&n) => OsKey::F((n - 0xFFBE + 1) as u8),
            _ => return None,
        })
    }

    fn detect_dpi_scale(api: &X11Api, dpy: *mut c_void) -> u32 {
        for var in ["GDK_SCALE", "QT_SCALE_FACTOR"] {
            if let Ok(val) = std::env::var(var)
                && let Ok(parsed) = val.trim().parse::<f64>()
                && parsed >= 1.0
            {
                return parsed.round().clamp(1.0, 4.0) as u32;
            }
        }
        if let Some(res_fn) = api.resource_manager_string {
            let ptr = unsafe { res_fn(dpy) };
            if !ptr.is_null()
                && let Ok(text) = unsafe { std::ffi::CStr::from_ptr(ptr) }.to_str()
            {
                for line in text.lines() {
                    if let Some(rest) = line.strip_prefix("Xft.dpi:")
                        && let Ok(dpi) = rest.trim().parse::<f64>()
                        && dpi >= 48.0
                    {
                        return ((dpi + 48.0) / 96.0).floor().clamp(1.0, 4.0) as u32;
                    }
                }
            }
        }
        1
    }

    #[inline]
    fn keycode_bit(pressed: &[u64; 4], keycode: c_uint) -> bool {
        let code = (keycode as usize) & 0xFF;
        (pressed[code / 64] & (1u64 << (code % 64))) != 0
    }

    #[inline]
    fn set_keycode_bit(pressed: &mut [u64; 4], keycode: c_uint, down: bool) {
        let code = (keycode as usize) & 0xFF;
        let mask = 1u64 << (code % 64);
        if down {
            pressed[code / 64] |= mask;
        } else {
            pressed[code / 64] &= !mask;
        }
    }

    pub(crate) struct PlatformWindow {
        api: X11Api,
        dpy: *mut c_void,
        screen: c_int,
        win: c_ulong,
        wm_delete: c_ulong,
        clipboard_atom: c_ulong,
        utf8_atom: c_ulong,
        selection_prop: c_ulong,
        xim: *mut c_void,
        xic: *mut c_void,
        detectable_repeat: bool,
        ime_enabled: bool,
        pressed_keycodes: [u64; 4],
        width: u32,
        height: u32,
        dpi_scale: u32,
        pixels: Vec<u32>,
    }

    impl PlatformWindow {
        pub(crate) fn open(title: &str, width: u32, height: u32) -> Result<Self, String> {
            let api = X11Api::load()?;
            unsafe {
                let _ = setlocale(LC_CTYPE, b"\0".as_ptr().cast());
                if let Some(set_mods) = api.set_locale_modifiers {
                    let _ = set_mods(b"\0".as_ptr().cast());
                }
            }
            let dpy = unsafe { (api.open_display)(core::ptr::null()) };
            if dpy.is_null() {
                return Err("cannot open X11 display".into());
            }
            let dpi_scale = detect_dpi_scale(&api, dpy);
            let screen = unsafe { (api.default_screen)(dpy) };
            let root = unsafe { (api.root_window)(dpy, screen) };
            let black = unsafe { (api.black_pixel)(dpy, screen) };
            let w = width.max(1).saturating_mul(dpi_scale);
            let h = height.max(1).saturating_mul(dpi_scale);
            let win = unsafe { (api.create_simple_window)(dpy, root, 0, 0, w, h, 0, black, black) };
            let title_c = CString::new(title).unwrap_or_else(|_| CString::new("liuli").unwrap());
            let mut hints = XSizeHints {
                flags: P_MIN_SIZE,
                min_width: (320 * dpi_scale) as c_int,
                min_height: (240 * dpi_scale) as c_int,
                ..Default::default()
            };
            unsafe {
                (api.store_name)(dpy, win, title_c.as_ptr());
                (api.set_wm_normal_hints)(dpy, win, &mut hints);
                (api.select_input)(
                    dpy,
                    win,
                    EXPOSURE_MASK
                        | KEY_PRESS_MASK
                        | KEY_RELEASE_MASK
                        | BUTTON_PRESS_MASK
                        | BUTTON_RELEASE_MASK
                        | POINTER_MOTION_MASK
                        | STRUCTURE_NOTIFY_MASK
                        | FOCUS_CHANGE_MASK,
                );
            }
            let mut wm_delete =
                unsafe { (api.intern_atom)(dpy, b"WM_DELETE_WINDOW\0".as_ptr().cast(), 0) };
            let clipboard_atom =
                unsafe { (api.intern_atom)(dpy, b"CLIPBOARD\0".as_ptr().cast(), 0) };
            let utf8_atom = unsafe { (api.intern_atom)(dpy, b"UTF8_STRING\0".as_ptr().cast(), 0) };
            let selection_prop =
                unsafe { (api.intern_atom)(dpy, b"LIULI_SELECTION\0".as_ptr().cast(), 0) };

            let mut detectable_repeat = false;
            if let Some(xkb_repeat) = api.xkb_set_detectable_auto_repeat {
                let mut supported = 0;
                unsafe {
                    if xkb_repeat(dpy, 1, &mut supported) != 0 && supported != 0 {
                        detectable_repeat = true;
                    }
                }
            }

            let mut xim = core::ptr::null_mut();
            let mut xic = core::ptr::null_mut();
            if let (Some(open_im), Some(create_ic)) = (api.open_im, api.create_ic) {
                xim = unsafe {
                    open_im(
                        dpy,
                        core::ptr::null_mut(),
                        core::ptr::null_mut(),
                        core::ptr::null_mut(),
                    )
                };
                if !xim.is_null() {
                    xic = unsafe {
                        create_ic(
                            xim,
                            b"inputStyle\0".as_ptr().cast::<c_char>(),
                            XIM_PREEDIT_NOTHING | XIM_STATUS_NOTHING,
                            b"clientWindow\0".as_ptr().cast::<c_char>(),
                            win,
                            b"focusWindow\0".as_ptr().cast::<c_char>(),
                            win,
                            core::ptr::null::<c_char>(),
                        )
                    };
                }
            }

            unsafe {
                (api.set_wm_protocols)(dpy, win, &mut wm_delete, 1);
                (api.map_window)(dpy, win);
                if !xic.is_null()
                    && let Some(focus_fn) = api.set_ic_focus
                {
                    focus_fn(xic);
                }
                (api.flush)(dpy);
            }
            Ok(Self {
                api,
                dpy,
                screen,
                win,
                wm_delete,
                clipboard_atom,
                utf8_atom,
                selection_prop,
                xim,
                xic,
                detectable_repeat,
                ime_enabled: false,
                pressed_keycodes: [0; 4],
                width: w,
                height: h,
                dpi_scale,
                pixels: Vec::new(),
            })
        }

        pub(crate) fn client_size(&self) -> (u32, u32) {
            (self.width, self.height)
        }

        pub(crate) fn dpi_scale(&self) -> u32 {
            self.dpi_scale.max(1)
        }

        pub(crate) fn set_title(&mut self, title: &str) {
            if let Ok(c) = CString::new(title) {
                unsafe {
                    (self.api.store_name)(self.dpy, self.win, c.as_ptr());
                    (self.api.flush)(self.dpy);
                }
            }
        }

        pub(crate) fn set_text_input_enabled(&mut self, enabled: bool) {
            self.ime_enabled = enabled;
            if !self.xic.is_null() {
                unsafe {
                    if enabled {
                        if let Some(f) = self.api.set_ic_focus {
                            f(self.xic);
                        }
                    } else if let Some(f) = self.api.unset_ic_focus {
                        f(self.xic);
                    }
                }
            }
        }

        pub(crate) fn set_ime_area(&mut self, area: Option<ImeRect>) {
            if self.xic.is_null() || !self.ime_enabled {
                return;
            }
            let Some(area) = area else {
                return;
            };
            if let (Some(va_list), Some(set_vals)) =
                (self.api.va_create_nested_list, self.api.set_ic_values)
            {
                let spot = XPoint {
                    x: area.x.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                    y: area
                        .y
                        .saturating_add(area.h as i32)
                        .clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                };
                unsafe {
                    let preedit = va_list(
                        0,
                        b"spotLocation\0".as_ptr().cast::<c_char>(),
                        &spot as *const XPoint,
                        core::ptr::null::<c_char>(),
                    );
                    if !preedit.is_null() {
                        let _ = set_vals(
                            self.xic,
                            b"preeditAttributes\0".as_ptr().cast::<c_char>(),
                            preedit,
                            core::ptr::null::<c_char>(),
                        );
                        (self.api.free)(preedit);
                    }
                }
            }
        }

        pub(crate) fn present(&mut self, pixels: &[u32], width: u32, height: u32) {
            if width == 0 || height == 0 || pixels.len() < (width as usize) * (height as usize) {
                return;
            }
            self.pixels.clear();
            self.pixels.extend(pixels.iter().map(|&p| p | 0xFF00_0000));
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
                    if let Some(filter) = self.api.filter_event
                        && filter(&mut ev, 0) != 0
                    {
                        continue;
                    }
                    let ty = ev.type_;
                    match ty {
                        EXPOSE => out.push(OsEvent::RedrawRequested),
                        FOCUS_IN => {
                            if !self.xic.is_null()
                                && self.ime_enabled
                                && let Some(f) = self.api.set_ic_focus
                            {
                                f(self.xic);
                            }
                        }
                        FOCUS_OUT => {
                            self.pressed_keycodes = [0; 4];
                            if !self.xic.is_null()
                                && let Some(f) = self.api.unset_ic_focus
                            {
                                f(self.xic);
                            }
                            out.push(OsEvent::FocusLost);
                        }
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
                                4 => out.push(OsEvent::Wheel {
                                    x: Some(b.x),
                                    y: Some(b.y),
                                    dx: 0,
                                    dy: -36,
                                }),
                                5 => out.push(OsEvent::Wheel {
                                    x: Some(b.x),
                                    y: Some(b.y),
                                    dx: 0,
                                    dy: 36,
                                }),
                                6 => out.push(OsEvent::Wheel {
                                    x: Some(b.x),
                                    y: Some(b.y),
                                    dx: -36,
                                    dy: 0,
                                }),
                                7 => out.push(OsEvent::Wheel {
                                    x: Some(b.x),
                                    y: Some(b.y),
                                    dx: 36,
                                    dy: 0,
                                }),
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
                            let repeat = keycode_bit(&self.pressed_keycodes, k.keycode);
                            set_keycode_bit(&mut self.pressed_keycodes, k.keycode, true);
                            let shift = (k.state & 1) != 0;
                            let ctrl = (k.state & (1 << 2)) != 0;
                            let alt = (k.state & (1 << 3)) != 0;
                            let super_key = (k.state & (1 << 6)) != 0;
                            let mut buf = [0u8; 128];
                            let mut sym: c_ulong = 0;
                            let n = if !self.xic.is_null()
                                && self.ime_enabled
                                && let Some(utf8_fn) = self.api.utf8_lookup_string
                            {
                                let mut status: c_int = 0;
                                utf8_fn(
                                    self.xic,
                                    &mut k,
                                    buf.as_mut_ptr().cast(),
                                    buf.len() as c_int,
                                    &mut sym,
                                    &mut status,
                                )
                            } else {
                                (self.api.lookup_string)(
                                    &mut k,
                                    buf.as_mut_ptr().cast(),
                                    buf.len() as c_int,
                                    &mut sym,
                                    core::ptr::null_mut(),
                                )
                            };
                            if ctrl && !alt && !super_key && (sym == 0x0076 || sym == 0x0056) {
                                if !repeat && self.clipboard_atom != 0 && self.utf8_atom != 0 {
                                    (self.api.convert_selection)(
                                        self.dpy,
                                        self.clipboard_atom,
                                        self.utf8_atom,
                                        self.selection_prop,
                                        self.win,
                                        0,
                                    );
                                    (self.api.flush)(self.dpy);
                                }
                                continue;
                            }
                            if !ctrl && !alt && !super_key {
                                if let Some(key) = map_keysym(sym, shift) {
                                    out.push(OsEvent::KeyDown { key, repeat });
                                }
                                if n > 0 {
                                    let len = (n as usize).min(buf.len());
                                    if let Ok(text) = core::str::from_utf8(&buf[..len]) {
                                        let clean: String = text
                                            .chars()
                                            .filter(|&c| is_text_input_char(c))
                                            .collect();
                                        let mut chars = clean.chars();
                                        if let Some(first) = chars.next() {
                                            if chars.next().is_some() {
                                                out.push(OsEvent::ImeCommit(clean));
                                            } else {
                                                out.push(OsEvent::Char(first));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        KEY_RELEASE => {
                            let mut k = ev.key;
                            if !self.detectable_repeat
                                && let (Some(queued_fn), Some(peek_fn)) =
                                    (self.api.events_queued, self.api.peek_event)
                                && queued_fn(self.dpy, QUEUED_AFTER_READING) > 0
                            {
                                let mut next = XEventRaw { pad: [0; 24] };
                                peek_fn(self.dpy, &mut next);
                                if next.type_ == KEY_PRESS
                                    && next.key.time == k.time
                                    && next.key.keycode == k.keycode
                                {
                                    continue;
                                }
                            }
                            set_keycode_bit(&mut self.pressed_keycodes, k.keycode, false);
                            let shift = (k.state & 1) != 0;
                            let mut sym: c_ulong = 0;
                            let _ = (self.api.lookup_string)(
                                &mut k,
                                core::ptr::null_mut(),
                                0,
                                &mut sym,
                                core::ptr::null_mut(),
                            );
                            if let Some(key) = map_keysym(sym, shift) {
                                out.push(OsEvent::KeyUp(key));
                            }
                        }
                        SELECTION_NOTIFY => {
                            let sel = ev.selection;
                            if sel.property != 0 {
                                let mut actual_type: c_ulong = 0;
                                let mut actual_format: c_int = 0;
                                let mut nitems: c_ulong = 0;
                                let mut bytes_after: c_ulong = 0;
                                let mut prop: *mut u8 = core::ptr::null_mut();
                                let rc = (self.api.get_window_property)(
                                    self.dpy,
                                    self.win,
                                    sel.property,
                                    0,
                                    4096,
                                    1,
                                    0,
                                    &mut actual_type,
                                    &mut actual_format,
                                    &mut nitems,
                                    &mut bytes_after,
                                    &mut prop,
                                );
                                if rc == 0 && actual_format == 8 && nitems > 0 && !prop.is_null() {
                                    let bytes = core::slice::from_raw_parts(prop, nitems as usize);
                                    let text = String::from_utf8_lossy(bytes).into_owned();
                                    if !text.is_empty() {
                                        out.push(OsEvent::Paste(text));
                                    }
                                }
                                if !prop.is_null() {
                                    (self.api.free)(prop.cast());
                                }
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
                if !self.xic.is_null()
                    && let Some(destroy_ic) = self.api.destroy_ic
                {
                    destroy_ic(self.xic);
                }
                if !self.xim.is_null()
                    && let Some(close_im) = self.api.close_im
                {
                    let _ = close_im(self.xim);
                }
                (self.api.destroy_window)(self.dpy, self.win);
                (self.api.close_display)(self.dpy);
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::{ImeRect, OsEvent, OsKey, is_text_input_char};
    use core::ffi::{c_char, c_void};
    use std::ffi::{CStr, CString};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Once, OnceLock};
    use std::time::Duration;

    type Id = *mut c_void;
    type Sel = *mut c_void;
    type Class = *mut c_void;

    #[cfg(target_arch = "aarch64")]
    type ObjCBool = bool;
    #[cfg(not(target_arch = "aarch64"))]
    type ObjCBool = i8;

    #[cfg(target_arch = "aarch64")]
    #[inline]
    fn to_objc_bool(v: bool) -> ObjCBool {
        v
    }
    #[cfg(not(target_arch = "aarch64"))]
    #[inline]
    fn to_objc_bool(v: bool) -> ObjCBool {
        i8::from(v)
    }

    #[cfg(target_arch = "aarch64")]
    const BOOL_RET_ENC: &[u8] = b"B@:\0";
    #[cfg(not(target_arch = "aarch64"))]
    const BOOL_RET_ENC: &[u8] = b"c@:\0";

    #[cfg(target_arch = "aarch64")]
    const BOOL_RET_ID_ENC: &[u8] = b"B@:@\0";
    #[cfg(not(target_arch = "aarch64"))]
    const BOOL_RET_ID_ENC: &[u8] = b"c@:@\0";

    const NS_EVENT_MASK_ANY: u64 = u64::MAX;
    const NS_WINDOW_STYLE_MASK: usize = (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3);
    const NS_NOT_FOUND: usize = isize::MAX as usize;
    const MOD_SHIFT: usize = 1 << 17;
    const MOD_CTRL: usize = 1 << 18;
    const MOD_ALT: usize = 1 << 19;
    const MOD_CMD: usize = 1 << 20;

    static APP_TERMINATE_REQUESTED: AtomicBool = AtomicBool::new(false);

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct CGSize {
        width: f64,
        height: f64,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct NSRange {
        location: usize,
        length: usize,
    }

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFRunLoopDefaultMode: Id;
        fn CFDataCreate(allocator: Id, bytes: *const u8, length: isize) -> Id;
        fn CFRelease(cf: Id);
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        static kCGColorSpaceSRGB: Id;
        fn CGColorSpaceCreateWithName(name: Id) -> Id;
        fn CGColorSpaceCreateDeviceRGB() -> Id;
        fn CGColorSpaceRelease(space: Id);
        fn CGDataProviderCreateWithCFData(data: Id) -> Id;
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
    #[link(name = "QuartzCore", kind = "framework")]
    unsafe extern "C" {
        static kCAFilterNearest: Id;
        static kCAGravityResizeAspect: Id;
    }
    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
        fn objc_getClass(name: *const c_char) -> Class;
        fn objc_allocateClassPair(superclass: Class, name: *const c_char, extra: usize) -> Class;
        fn objc_registerClassPair(cls: Class);
        fn objc_getProtocol(name: *const c_char) -> *mut c_void;
        fn class_addProtocol(cls: Class, protocol: *mut c_void) -> bool;
        fn class_addMethod(cls: Class, name: Sel, imp: *const c_void, types: *const c_char)
        -> bool;
        fn class_addIvar(
            cls: Class,
            name: *const c_char,
            size: usize,
            alignment: u8,
            types: *const c_char,
        ) -> bool;
        fn class_getInstanceVariable(cls: Class, name: *const c_char) -> *mut c_void;
        fn ivar_getOffset(ivar: *mut c_void) -> isize;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_msgSend();
        #[cfg(target_arch = "x86_64")]
        fn objc_msgSend_stret();
    }

    struct AutoreleasePool(*mut c_void);

    impl AutoreleasePool {
        #[inline]
        fn new() -> Self {
            Self(unsafe { objc_autoreleasePoolPush() })
        }
    }

    impl Drop for AutoreleasePool {
        #[inline]
        fn drop(&mut self) {
            unsafe { objc_autoreleasePoolPop(self.0) };
        }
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

    unsafe fn msg_bool_set(obj: Id, s: Sel, v: ObjCBool) {
        let f: unsafe extern "C" fn(Id, Sel, ObjCBool) =
            unsafe { core::mem::transmute(objc_msgSend as *const c_void) };
        unsafe { f(obj, s, v) }
    }

    unsafe fn msg_bool_ret(obj: Id, s: Sel) -> bool {
        let f: unsafe extern "C" fn(Id, Sel) -> ObjCBool =
            unsafe { core::mem::transmute(objc_msgSend as *const c_void) };
        unsafe { f(obj, s) != to_objc_bool(false) }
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

    unsafe fn msg_set_f64(obj: Id, s: Sel, v: f64) {
        let f: unsafe extern "C" fn(Id, Sel, f64) =
            unsafe { core::mem::transmute(objc_msgSend as *const c_void) };
        unsafe { f(obj, s, v) }
    }

    unsafe fn msg_rect(obj: Id, s: Sel) -> CGRect {
        #[cfg(target_arch = "aarch64")]
        {
            let f: unsafe extern "C" fn(Id, Sel) -> CGRect =
                unsafe { core::mem::transmute(objc_msgSend as *const c_void) };
            unsafe { f(obj, s) }
        }
        #[cfg(target_arch = "x86_64")]
        {
            let f: unsafe extern "C" fn(*mut CGRect, Id, Sel) =
                unsafe { core::mem::transmute(objc_msgSend_stret as *const c_void) };
            let mut out = CGRect::default();
            unsafe { f(&mut out, obj, s) };
            out
        }
    }

    unsafe fn msg_convert_rect_to_screen(win: Id, r: CGRect) -> CGRect {
        #[cfg(target_arch = "aarch64")]
        {
            let f: unsafe extern "C" fn(Id, Sel, CGRect) -> CGRect =
                unsafe { core::mem::transmute(objc_msgSend as *const c_void) };
            unsafe { f(win, sel(b"convertRectToScreen:\0"), r) }
        }
        #[cfg(target_arch = "x86_64")]
        {
            let f: unsafe extern "C" fn(*mut CGRect, Id, Sel, CGRect) =
                unsafe { core::mem::transmute(objc_msgSend_stret as *const c_void) };
            let mut out = CGRect::default();
            unsafe { f(&mut out, win, sel(b"convertRectToScreen:\0"), r) };
            out
        }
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

    unsafe fn extract_ns_string(obj: Id) -> String {
        if obj.is_null() {
            return String::new();
        }
        unsafe {
            let resp_fn: unsafe extern "C" fn(Id, Sel, Sel) -> ObjCBool =
                core::mem::transmute(objc_msgSend as *const c_void);
            let str_sel = sel(b"string\0");
            let ns_str =
                if resp_fn(obj, sel(b"respondsToSelector:\0"), str_sel) != to_objc_bool(false) {
                    msg_id(obj, str_sel)
                } else {
                    obj
                };
            if ns_str.is_null() {
                return String::new();
            }
            let utf8_fn: unsafe extern "C" fn(Id, Sel) -> *const c_char =
                core::mem::transmute(objc_msgSend as *const c_void);
            let cstr = utf8_fn(ns_str, sel(b"UTF8String\0"));
            if cstr.is_null() {
                String::new()
            } else {
                CStr::from_ptr(cstr).to_string_lossy().into_owned()
            }
        }
    }

    fn map_macos_keycode(code: u16, shift: bool) -> Option<OsKey> {
        Some(match code {
            0x24 => OsKey::Enter,
            0x30 => OsKey::Tab { shift },
            0x31 => OsKey::Space,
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
            0x62 => OsKey::F(7),
            0x64 => OsKey::F(8),
            0x65 => OsKey::F(9),
            0x6D => OsKey::F(10),
            0x67 => OsKey::F(11),
            0x6F => OsKey::F(12),
            _ => return None,
        })
    }

    #[inline]
    fn accumulate_precise_scroll(accum: &mut f64, delta: f64) -> i32 {
        *accum += delta;
        let steps = accum.trunc() as i32;
        if steps != 0 {
            *accum -= steps as f64;
        }
        steps
    }

    #[derive(Default)]
    struct MacState {
        app: Id,
        window: Id,
        view: Id,
        width: u32,
        height: u32,
        backing_scale: f64,
        ime_enabled: bool,
        cursor_in_view: bool,
        ime_session_open: bool,
        ime_handled_this_key: bool,
        unmarked_key_down: bool,
        marked_text: String,
        ime_area: Option<ImeRect>,
        scroll_accum_x: f64,
        scroll_accum_y: f64,
        events: Vec<OsEvent>,
    }

    struct ObjcClasses {
        app_delegate: Class,
        win_delegate: Class,
        sim_view: Class,
        win_state_offset: isize,
        view_state_offset: isize,
    }

    unsafe impl Send for ObjcClasses {}
    unsafe impl Sync for ObjcClasses {}

    static OBJC_CLASSES: OnceLock<ObjcClasses> = OnceLock::new();

    #[inline]
    unsafe fn set_ptr_ivar(obj: Id, offset: isize, ptr: *mut MacState) {
        let slot = unsafe { (obj as *mut u8).offset(offset).cast::<*mut MacState>() };
        unsafe { *slot = ptr };
    }

    #[inline]
    unsafe fn get_state<'a>(obj: Id, offset: isize) -> Option<&'a mut MacState> {
        let slot = unsafe { (obj as *const u8).offset(offset).cast::<*mut MacState>() };
        let ptr = unsafe { *slot };
        if ptr.is_null() {
            None
        } else {
            Some(unsafe { &mut *ptr })
        }
    }

    #[inline]
    unsafe fn classes() -> &'static ObjcClasses {
        OBJC_CLASSES.get_or_init(|| unsafe {
            let ns_obj = cls(b"NSObject\0");
            let app_del = objc_allocateClassPair(ns_obj, b"LiuliAppDelegate\0".as_ptr().cast(), 0);
            class_addMethod(
                app_del,
                sel(b"applicationShouldTerminate:\0"),
                app_should_terminate as *const c_void,
                b"Q@:@\0".as_ptr().cast(),
            );
            objc_registerClassPair(app_del);

            let win_del =
                objc_allocateClassPair(ns_obj, b"LiuliWindowDelegate\0".as_ptr().cast(), 0);
            let ptr_align = core::mem::align_of::<*mut c_void>().trailing_zeros() as u8;
            class_addIvar(
                win_del,
                b"_liuliState\0".as_ptr().cast(),
                core::mem::size_of::<*mut c_void>(),
                ptr_align,
                b"^v\0".as_ptr().cast(),
            );
            class_addMethod(
                win_del,
                sel(b"windowShouldClose:\0"),
                win_should_close as *const c_void,
                BOOL_RET_ID_ENC.as_ptr().cast(),
            );
            class_addMethod(
                win_del,
                sel(b"windowDidResize:\0"),
                win_did_resize as *const c_void,
                b"v@:@\0".as_ptr().cast(),
            );
            class_addMethod(
                win_del,
                sel(b"windowDidChangeBackingProperties:\0"),
                win_did_resize as *const c_void,
                b"v@:@\0".as_ptr().cast(),
            );
            class_addMethod(
                win_del,
                sel(b"windowDidResignKey:\0"),
                win_did_resign_key as *const c_void,
                b"v@:@\0".as_ptr().cast(),
            );
            objc_registerClassPair(win_del);

            let ns_view = cls(b"NSView\0");
            let sim_view = objc_allocateClassPair(ns_view, b"LiuliSimView\0".as_ptr().cast(), 0);
            let proto = objc_getProtocol(b"NSTextInputClient\0".as_ptr().cast());
            if !proto.is_null() {
                class_addProtocol(sim_view, proto);
            }
            class_addIvar(
                sim_view,
                b"_liuliState\0".as_ptr().cast(),
                core::mem::size_of::<*mut c_void>(),
                ptr_align,
                b"^v\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"acceptsFirstResponder\0"),
                view_yes as *const c_void,
                BOOL_RET_ENC.as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"isOpaque\0"),
                view_yes as *const c_void,
                BOOL_RET_ENC.as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"keyDown:\0"),
                view_key_down as *const c_void,
                b"v@:@\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"keyUp:\0"),
                view_key_up as *const c_void,
                b"v@:@\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"doCommandBySelector:\0"),
                view_do_command as *const c_void,
                b"v@::\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"insertText:replacementRange:\0"),
                view_insert_text as *const c_void,
                b"v@:@{_NSRange=QQ}\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"setMarkedText:selectedRange:replacementRange:\0"),
                view_set_marked_text as *const c_void,
                b"v@:@{_NSRange=QQ}{_NSRange=QQ}\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"unmarkText\0"),
                view_unmark_text as *const c_void,
                b"v@:\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"hasMarkedText\0"),
                view_has_marked_text as *const c_void,
                BOOL_RET_ENC.as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"markedRange\0"),
                view_marked_range as *const c_void,
                b"{_NSRange=QQ}@:\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"selectedRange\0"),
                view_selected_range as *const c_void,
                b"{_NSRange=QQ}@:\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"validAttributesForMarkedText\0"),
                view_valid_attributes as *const c_void,
                b"@@:\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"attributedSubstringForProposedRange:actualRange:\0"),
                view_attr_substring as *const c_void,
                b"@@:{_NSRange=QQ}^{_NSRange=QQ}\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"characterIndexForPoint:\0"),
                view_char_index_for_point as *const c_void,
                b"Q@:{CGPoint=dd}\0".as_ptr().cast(),
            );
            class_addMethod(
                sim_view,
                sel(b"firstRectForCharacterRange:actualRange:\0"),
                view_first_rect as *const c_void,
                b"{CGRect={CGPoint=dd}{CGSize=dd}}@:{_NSRange=QQ}^{_NSRange=QQ}\0"
                    .as_ptr()
                    .cast(),
            );
            objc_registerClassPair(sim_view);

            let win_ivar = class_getInstanceVariable(win_del, b"_liuliState\0".as_ptr().cast());
            let view_ivar = class_getInstanceVariable(sim_view, b"_liuliState\0".as_ptr().cast());
            ObjcClasses {
                app_delegate: app_del,
                win_delegate: win_del,
                sim_view,
                win_state_offset: ivar_getOffset(win_ivar),
                view_state_offset: ivar_getOffset(view_ivar),
            }
        })
    }

    unsafe extern "C" fn app_should_terminate(_self: Id, _cmd: Sel, _app: Id) -> usize {
        APP_TERMINATE_REQUESTED.store(true, Ordering::SeqCst);
        0
    }

    unsafe extern "C" fn win_should_close(obj: Id, _cmd: Sel, _sender: Id) -> ObjCBool {
        let offset = unsafe { classes().win_state_offset };
        if let Some(st) = unsafe { get_state(obj, offset) } {
            st.events.push(OsEvent::Closed);
        }
        to_objc_bool(false)
    }

    unsafe extern "C" fn win_did_resize(obj: Id, _cmd: Sel, _notif: Id) {
        let offset = unsafe { classes().win_state_offset };
        if let Some(st) = unsafe { get_state(obj, offset) } {
            unsafe { refresh_backing_metrics(st, true) };
        }
    }

    unsafe extern "C" fn win_did_resign_key(obj: Id, _cmd: Sel, _notif: Id) {
        let offset = unsafe { classes().win_state_offset };
        if let Some(st) = unsafe { get_state(obj, offset) } {
            st.ime_session_open = false;
            st.marked_text.clear();
            st.events.push(OsEvent::FocusLost);
        }
    }

    unsafe extern "C" fn view_yes(_self: Id, _cmd: Sel) -> ObjCBool {
        to_objc_bool(true)
    }

    unsafe extern "C" fn view_do_command(_self: Id, _cmd: Sel, _sel_arg: Sel) {}

    unsafe fn read_pasteboard_text() -> Option<String> {
        unsafe {
            let pb = msg_id(cls(b"NSPasteboard\0"), sel(b"generalPasteboard\0"));
            if pb.is_null() {
                return None;
            }
            let ptype = ns_string("public.utf8-plain-text");
            let s_id = msg_id_id(pb, sel(b"stringForType:\0"), ptype);
            if s_id.is_null() {
                return None;
            }
            let text = extract_ns_string(s_id);
            (!text.is_empty()).then_some(text)
        }
    }

    unsafe extern "C" fn view_key_down(obj: Id, _cmd: Sel, ev: Id) {
        let offset = unsafe { classes().view_state_offset };
        let Some(st) = (unsafe { get_state(obj, offset) }) else {
            return;
        };
        unsafe {
            let mods_fn: unsafe extern "C" fn(Id, Sel) -> usize =
                core::mem::transmute(objc_msgSend as *const c_void);
            let key_fn: unsafe extern "C" fn(Id, Sel) -> u16 =
                core::mem::transmute(objc_msgSend as *const c_void);
            let mods = mods_fn(ev, sel(b"modifierFlags\0"));
            let code = key_fn(ev, sel(b"keyCode\0"));
            let repeat = msg_bool_ret(ev, sel(b"isARepeat\0"));
            let shift = (mods & MOD_SHIFT) != 0;
            let ctrl = (mods & MOD_CTRL) != 0;
            let alt = (mods & MOD_ALT) != 0;
            let cmd = (mods & MOD_CMD) != 0;

            if cmd || (ctrl && !alt) {
                let raw = extract_ns_string(msg_id(ev, sel(b"charactersIgnoringModifiers\0")));
                let ch = raw.chars().next().map(|c| c.to_ascii_lowercase());
                if cmd {
                    match ch {
                        Some('q') | Some('w') => st.events.push(OsEvent::Closed),
                        Some('m') => {
                            msg_set_id(st.window, sel(b"miniaturize:\0"), core::ptr::null_mut())
                        }
                        Some('h') => msg_set_id(st.app, sel(b"hide:\0"), core::ptr::null_mut()),
                        Some('v') if !repeat => {
                            if let Some(text) = read_pasteboard_text() {
                                st.events.push(OsEvent::Paste(text));
                            }
                        }
                        _ => {}
                    }
                } else if ch == Some('v') && !repeat {
                    if let Some(text) = read_pasteboard_text() {
                        st.events.push(OsEvent::Paste(text));
                    }
                }
                return;
            }

            if st.ime_enabled {
                let was_marked = st.ime_session_open;
                st.unmarked_key_down = !was_marked;
                st.ime_handled_this_key = false;
                let ic = msg_id(obj, sel(b"inputContext\0"));
                if !ic.is_null() {
                    let handle_fn: unsafe extern "C" fn(Id, Sel, Id) -> ObjCBool =
                        core::mem::transmute(objc_msgSend as *const c_void);
                    let _ = handle_fn(ic, sel(b"handleEvent:\0"), ev);
                } else {
                    let raw = extract_ns_string(msg_id(ev, sel(b"characters\0")));
                    let clean: String = raw.chars().filter(|&c| is_text_input_char(c)).collect();
                    if !clean.is_empty() {
                        st.ime_handled_this_key = true;
                        st.events.push(if was_marked {
                            OsEvent::ImeCommit(clean)
                        } else {
                            OsEvent::DirectText(clean)
                        });
                    }
                }
                // handleEvent can call back into the view and mutate its marked text.
                let Some(st) = get_state(obj, offset) else {
                    return;
                };
                st.unmarked_key_down = false;
                if !was_marked
                    && !st.ime_session_open
                    && !st.ime_handled_this_key
                    && let Some(key) = map_macos_keycode(code, shift)
                {
                    st.events.push(OsEvent::KeyDown { key, repeat });
                }
                return;
            }

            if let Some(key) = map_macos_keycode(code, shift) {
                st.events.push(OsEvent::KeyDown { key, repeat });
            }
        }
    }

    unsafe extern "C" fn view_key_up(obj: Id, _cmd: Sel, ev: Id) {
        let offset = unsafe { classes().view_state_offset };
        let Some(st) = (unsafe { get_state(obj, offset) }) else {
            return;
        };
        if st.ime_session_open {
            return;
        }
        unsafe {
            let mods_fn: unsafe extern "C" fn(Id, Sel) -> usize =
                core::mem::transmute(objc_msgSend as *const c_void);
            let key_fn: unsafe extern "C" fn(Id, Sel) -> u16 =
                core::mem::transmute(objc_msgSend as *const c_void);
            let shift = (mods_fn(ev, sel(b"modifierFlags\0")) & MOD_SHIFT) != 0;
            if let Some(key) = map_macos_keycode(key_fn(ev, sel(b"keyCode\0")), shift) {
                st.events.push(OsEvent::KeyUp(key));
            }
        }
    }

    unsafe extern "C" fn view_insert_text(obj: Id, _cmd: Sel, string: Id, _replacement: NSRange) {
        let offset = unsafe { classes().view_state_offset };
        let Some(st) = (unsafe { get_state(obj, offset) }) else {
            return;
        };
        let raw = unsafe { extract_ns_string(string) };
        let direct = st.unmarked_key_down && !st.ime_session_open;
        st.ime_session_open = false;
        st.marked_text.clear();
        st.ime_handled_this_key = true;
        let clean: String = raw.chars().filter(|&c| is_text_input_char(c)).collect();
        if !clean.is_empty() {
            st.events.push(if direct {
                OsEvent::DirectText(clean)
            } else {
                OsEvent::ImeCommit(clean)
            });
        }
    }

    unsafe extern "C" fn view_set_marked_text(
        obj: Id,
        _cmd: Sel,
        string: Id,
        _selected: NSRange,
        _replacement: NSRange,
    ) {
        let offset = unsafe { classes().view_state_offset };
        let Some(st) = (unsafe { get_state(obj, offset) }) else {
            return;
        };
        let s = unsafe { extract_ns_string(string) };
        st.unmarked_key_down = false;
        if !st.ime_session_open && !s.is_empty() {
            st.events.push(OsEvent::ImeStart);
            st.ime_session_open = true;
        }
        st.marked_text = s.clone();
        st.ime_handled_this_key = true;
        st.events.push(OsEvent::ImePreedit(s));
    }

    unsafe extern "C" fn view_unmark_text(obj: Id, _cmd: Sel) {
        let offset = unsafe { classes().view_state_offset };
        let Some(st) = (unsafe { get_state(obj, offset) }) else {
            return;
        };
        if st.ime_session_open {
            st.ime_session_open = false;
            st.marked_text.clear();
            st.ime_handled_this_key = true;
            st.events.push(OsEvent::ImeCancel);
        }
    }

    unsafe extern "C" fn view_has_marked_text(obj: Id, _cmd: Sel) -> ObjCBool {
        let offset = unsafe { classes().view_state_offset };
        let has = unsafe { get_state(obj, offset) }.is_some_and(|st| !st.marked_text.is_empty());
        to_objc_bool(has)
    }

    unsafe extern "C" fn view_marked_range(obj: Id, _cmd: Sel) -> NSRange {
        let offset = unsafe { classes().view_state_offset };
        if let Some(st) = unsafe { get_state(obj, offset) }
            && !st.marked_text.is_empty()
        {
            return NSRange {
                location: 0,
                length: st.marked_text.encode_utf16().count(),
            };
        }
        NSRange {
            location: NS_NOT_FOUND,
            length: 0,
        }
    }

    unsafe extern "C" fn view_selected_range(obj: Id, _cmd: Sel) -> NSRange {
        let offset = unsafe { classes().view_state_offset };
        let len =
            unsafe { get_state(obj, offset) }.map_or(0, |st| st.marked_text.encode_utf16().count());
        NSRange {
            location: len,
            length: 0,
        }
    }

    unsafe extern "C" fn view_valid_attributes(_obj: Id, _cmd: Sel) -> Id {
        unsafe { msg_id(cls(b"NSArray\0"), sel(b"array\0")) }
    }

    unsafe extern "C" fn view_attr_substring(
        _obj: Id,
        _cmd: Sel,
        _range: NSRange,
        _actual: *mut NSRange,
    ) -> Id {
        core::ptr::null_mut()
    }

    unsafe extern "C" fn view_char_index_for_point(_obj: Id, _cmd: Sel, _pt: CGPoint) -> usize {
        0
    }

    unsafe extern "C" fn view_first_rect(
        obj: Id,
        _cmd: Sel,
        _range: NSRange,
        _actual: *mut NSRange,
    ) -> CGRect {
        let offset = unsafe { classes().view_state_offset };
        let Some(st) = (unsafe { get_state(obj, offset) }) else {
            return CGRect::default();
        };
        unsafe {
            let bounds = msg_rect(st.view, sel(b"bounds\0"));
            let scale = st.backing_scale.max(1.0);
            let r = st.ime_area.unwrap_or(ImeRect {
                x: 20,
                y: 20,
                w: 8,
                h: 16,
            });
            let lx = (r.x as f64) / scale;
            let lw = (r.w.max(1) as f64) / scale;
            let lh = (r.h.max(1) as f64) / scale;
            let ly = bounds.size.height - ((r.y as f64) / scale) - lh;
            let view_rect = CGRect {
                origin: CGPoint { x: lx, y: ly },
                size: CGSize {
                    width: lw,
                    height: lh,
                },
            };
            msg_convert_rect_to_screen(st.window, view_rect)
        }
    }

    unsafe fn refresh_backing_metrics(st: &mut MacState, emit_event: bool) {
        unsafe {
            let scale_fn: unsafe extern "C" fn(Id, Sel) -> f64 =
                core::mem::transmute(objc_msgSend as *const c_void);
            let scale = scale_fn(st.window, sel(b"backingScaleFactor\0")).max(1.0);
            let bounds = msg_rect(st.view, sel(b"bounds\0"));
            let bw = (bounds.size.width * scale).round().max(1.0) as u32;
            let bh = (bounds.size.height * scale).round().max(1.0) as u32;
            let layer = msg_id(st.view, sel(b"layer\0"));
            if !layer.is_null() {
                msg_set_f64(layer, sel(b"setContentsScale:\0"), scale);
            }
            let changed =
                bw != st.width || bh != st.height || (scale - st.backing_scale).abs() > 0.01;
            st.backing_scale = scale;
            st.width = bw;
            st.height = bh;
            if emit_event && changed {
                st.events.push(OsEvent::Resized {
                    width: bw,
                    height: bh,
                });
                st.events.push(OsEvent::RedrawRequested);
            }
        }
    }

    unsafe fn install_main_menu(app: Id) {
        static MENU_ONCE: Once = Once::new();
        MENU_ONCE.call_once(|| unsafe {
            let init_title: unsafe extern "C" fn(Id, Sel, Id) -> Id =
                core::mem::transmute(objc_msgSend as *const c_void);
            let init_item: unsafe extern "C" fn(Id, Sel, Id, Sel, Id) -> Id =
                core::mem::transmute(objc_msgSend as *const c_void);

            let menubar = msg_id(msg_id(cls(b"NSMenu\0"), sel(b"alloc\0")), sel(b"init\0"));
            let app_menu_item = msg_id(
                msg_id(cls(b"NSMenuItem\0"), sel(b"alloc\0")),
                sel(b"init\0"),
            );
            msg_set_id(menubar, sel(b"addItem:\0"), app_menu_item);

            let app_menu = init_title(
                msg_id(cls(b"NSMenu\0"), sel(b"alloc\0")),
                sel(b"initWithTitle:\0"),
                ns_string("liuli"),
            );
            let hide_item = init_item(
                msg_id(cls(b"NSMenuItem\0"), sel(b"alloc\0")),
                sel(b"initWithTitle:action:keyEquivalent:\0"),
                ns_string("Hide"),
                sel(b"hide:\0"),
                ns_string("h"),
            );
            let quit_item = init_item(
                msg_id(cls(b"NSMenuItem\0"), sel(b"alloc\0")),
                sel(b"initWithTitle:action:keyEquivalent:\0"),
                ns_string("Quit"),
                sel(b"terminate:\0"),
                ns_string("q"),
            );
            msg_set_id(app_menu, sel(b"addItem:\0"), hide_item);
            msg_set_id(app_menu, sel(b"addItem:\0"), quit_item);
            msg_set_id(app_menu_item, sel(b"setSubmenu:\0"), app_menu);

            let win_menu_item = msg_id(
                msg_id(cls(b"NSMenuItem\0"), sel(b"alloc\0")),
                sel(b"init\0"),
            );
            msg_set_id(menubar, sel(b"addItem:\0"), win_menu_item);
            let win_menu = init_title(
                msg_id(cls(b"NSMenu\0"), sel(b"alloc\0")),
                sel(b"initWithTitle:\0"),
                ns_string("Window"),
            );
            let min_item = init_item(
                msg_id(cls(b"NSMenuItem\0"), sel(b"alloc\0")),
                sel(b"initWithTitle:action:keyEquivalent:\0"),
                ns_string("Minimize"),
                sel(b"performMiniaturize:\0"),
                ns_string("m"),
            );
            let close_item = init_item(
                msg_id(cls(b"NSMenuItem\0"), sel(b"alloc\0")),
                sel(b"initWithTitle:action:keyEquivalent:\0"),
                ns_string("Close Window"),
                sel(b"performClose:\0"),
                ns_string("w"),
            );
            msg_set_id(win_menu, sel(b"addItem:\0"), min_item);
            msg_set_id(win_menu, sel(b"addItem:\0"), close_item);
            msg_set_id(win_menu_item, sel(b"setSubmenu:\0"), win_menu);

            msg_set_id(app, sel(b"setMainMenu:\0"), menubar);
        });
    }

    pub(crate) struct PlatformWindow {
        app: Id,
        app_delegate: Id,
        win_delegate: Id,
        window: Id,
        view: Id,
        state: *mut MacState,
    }

    impl PlatformWindow {
        pub(crate) fn open(title: &str, width: u32, height: u32) -> Result<Self, String> {
            let _pool = AutoreleasePool::new();
            APP_TERMINATE_REQUESTED.store(false, Ordering::SeqCst);
            unsafe {
                let classes = classes();
                let app = msg_id(cls(b"NSApplication\0"), sel(b"sharedApplication\0"));
                if app.is_null() {
                    return Err("NSApplication unavailable".into());
                }
                let set_policy: unsafe extern "C" fn(Id, Sel, isize) -> ObjCBool =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let _ = set_policy(app, sel(b"setActivationPolicy:\0"), 0);
                let app_delegate = msg_id(
                    msg_id(classes.app_delegate, sel(b"alloc\0")),
                    sel(b"init\0"),
                );
                msg_set_id(app, sel(b"setDelegate:\0"), app_delegate);
                install_main_menu(app);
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
                let init_win: unsafe extern "C" fn(Id, Sel, CGRect, usize, usize, ObjCBool) -> Id =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let window = init_win(
                    alloc,
                    sel(b"initWithContentRect:styleMask:backing:defer:\0"),
                    frame,
                    NS_WINDOW_STYLE_MASK,
                    2,
                    to_objc_bool(false),
                );
                if window.is_null() {
                    msg_void(app_delegate, sel(b"release\0"));
                    return Err("NSWindow initialization failed".into());
                }

                let init_frame: unsafe extern "C" fn(Id, Sel, CGRect) -> Id =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let view = init_frame(
                    msg_id(classes.sim_view, sel(b"alloc\0")),
                    sel(b"initWithFrame:\0"),
                    CGRect {
                        origin: CGPoint::default(),
                        size: frame.size,
                    },
                );
                let win_delegate = msg_id(
                    msg_id(classes.win_delegate, sel(b"alloc\0")),
                    sel(b"init\0"),
                );

                let mut mac_state = Box::new(MacState {
                    app,
                    window,
                    view,
                    width: w,
                    height: h,
                    backing_scale: 1.0,
                    ..MacState::default()
                });
                refresh_backing_metrics(&mut mac_state, false);
                let state_ptr = Box::into_raw(mac_state);
                set_ptr_ivar(view, classes.view_state_offset, state_ptr);
                set_ptr_ivar(win_delegate, classes.win_state_offset, state_ptr);

                let ns_title = ns_string(title);
                msg_set_id(window, sel(b"setTitle:\0"), ns_title);
                msg_bool_set(
                    window,
                    sel(b"setReleasedWhenClosed:\0"),
                    to_objc_bool(false),
                );
                msg_bool_set(
                    window,
                    sel(b"setAcceptsMouseMovedEvents:\0"),
                    to_objc_bool(true),
                );
                let set_min_size: unsafe extern "C" fn(Id, Sel, CGSize) =
                    core::mem::transmute(objc_msgSend as *const c_void);
                set_min_size(
                    window,
                    sel(b"setContentMinSize:\0"),
                    CGSize {
                        width: 320.0,
                        height: 240.0,
                    },
                );
                msg_set_id(window, sel(b"setContentView:\0"), view);
                msg_set_id(window, sel(b"setDelegate:\0"), win_delegate);
                msg_bool_set(view, sel(b"setWantsLayer:\0"), to_objc_bool(true));
                let _ = msg_id_id(window, sel(b"makeFirstResponder:\0"), view);
                msg_set_id(
                    window,
                    sel(b"makeKeyAndOrderFront:\0"),
                    core::ptr::null_mut(),
                );
                msg_bool_set(
                    app,
                    sel(b"activateIgnoringOtherApps:\0"),
                    to_objc_bool(true),
                );
                Ok(Self {
                    app,
                    app_delegate,
                    win_delegate,
                    window,
                    view,
                    state: state_ptr,
                })
            }
        }

        pub(crate) fn client_size(&self) -> (u32, u32) {
            let _pool = AutoreleasePool::new();
            let st = unsafe { &mut *self.state };
            unsafe { refresh_backing_metrics(st, false) };
            (st.width, st.height)
        }

        pub(crate) fn dpi_scale(&self) -> u32 {
            let st = unsafe { &*self.state };
            st.backing_scale.round().max(1.0) as u32
        }

        pub(crate) fn set_title(&mut self, title: &str) {
            let _pool = AutoreleasePool::new();
            unsafe {
                let ns_title = ns_string(title);
                msg_set_id(self.window, sel(b"setTitle:\0"), ns_title);
            }
        }

        pub(crate) fn set_text_input_enabled(&mut self, enabled: bool) {
            let _pool = AutoreleasePool::new();
            let st = unsafe { &mut *self.state };
            st.ime_enabled = enabled;
            if !enabled && st.ime_session_open {
                st.ime_session_open = false;
                st.marked_text.clear();
                unsafe {
                    let ic = msg_id(self.view, sel(b"inputContext\0"));
                    if !ic.is_null() {
                        msg_void(ic, sel(b"discardMarkedText\0"));
                    }
                }
            }
        }

        pub(crate) fn set_ime_area(&mut self, area: Option<ImeRect>) {
            let st = unsafe { &mut *self.state };
            st.ime_area = area;
        }

        pub(crate) fn present(&mut self, pixels: &[u32], width: u32, height: u32) {
            if width == 0 || height == 0 || pixels.len() < (width as usize) * (height as usize) {
                return;
            }
            let _pool = AutoreleasePool::new();
            let st = unsafe { &*self.state };
            let count = (width as usize) * (height as usize);
            let mut argb = Vec::with_capacity(count);
            for &p in &pixels[..count] {
                argb.push(p | 0xFF00_0000);
            }
            unsafe {
                let cf_data = CFDataCreate(
                    core::ptr::null_mut(),
                    argb.as_ptr().cast(),
                    (argb.len() * 4) as isize,
                );
                if cf_data.is_null() {
                    return;
                }
                let dp = CGDataProviderCreateWithCFData(cf_data);
                CFRelease(cf_data);
                if dp.is_null() {
                    return;
                }
                let mut cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
                if cs.is_null() {
                    cs = CGColorSpaceCreateDeviceRGB();
                }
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
                    let ca_tx = cls(b"CATransaction\0");
                    msg_void(ca_tx, sel(b"begin\0"));
                    msg_bool_set(ca_tx, sel(b"setDisableActions:\0"), to_objc_bool(true));
                    let layer = msg_id(self.view, sel(b"layer\0"));
                    if !layer.is_null() {
                        msg_set_f64(layer, sel(b"setContentsScale:\0"), st.backing_scale);
                        msg_set_id(layer, sel(b"setMagnificationFilter:\0"), kCAFilterNearest);
                        msg_set_id(layer, sel(b"setMinificationFilter:\0"), kCAFilterNearest);
                        msg_set_id(layer, sel(b"setContentsGravity:\0"), kCAGravityResizeAspect);
                        msg_set_id(layer, sel(b"setContents:\0"), img);
                    }
                    msg_void(ca_tx, sel(b"commit\0"));
                    CGImageRelease(img);
                }
                if !cs.is_null() {
                    CGColorSpaceRelease(cs);
                }
                CGDataProviderRelease(dp);
            }
        }

        pub(crate) fn poll_events(&mut self, out: &mut Vec<OsEvent>) {
            let _pool = AutoreleasePool::new();
            let st = unsafe { &mut *self.state };
            unsafe {
                let next_fn: unsafe extern "C" fn(Id, Sel, u64, Id, Id, ObjCBool) -> Id =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let type_fn: unsafe extern "C" fn(Id, Sel) -> usize =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let loc_fn: unsafe extern "C" fn(Id, Sel) -> CGPoint =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let convert_pt_fn: unsafe extern "C" fn(Id, Sel, CGPoint, Id) -> CGPoint =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let delta_fn: unsafe extern "C" fn(Id, Sel) -> f64 =
                    core::mem::transmute(objc_msgSend as *const c_void);

                loop {
                    let ev = next_fn(
                        self.app,
                        sel(b"nextEventMatchingMask:untilDate:inMode:dequeue:\0"),
                        NS_EVENT_MASK_ANY,
                        core::ptr::null_mut(),
                        kCFRunLoopDefaultMode,
                        to_objc_bool(true),
                    );
                    if ev.is_null() {
                        break;
                    }
                    let ty = type_fn(ev, sel(b"type\0"));
                    let ev_win = msg_id(ev, sel(b"window\0"));
                    let bounds = msg_rect(self.view, sel(b"bounds\0"));
                    let scale = st.backing_scale.max(1.0);
                    let pt_to_client = |win_pt: CGPoint| -> (i32, i32, bool) {
                        let local = convert_pt_fn(
                            self.view,
                            sel(b"convertPoint:fromView:\0"),
                            win_pt,
                            core::ptr::null_mut(),
                        );
                        let inside = local.x >= 0.0
                            && local.y >= 0.0
                            && local.x <= bounds.size.width
                            && local.y <= bounds.size.height;
                        let px = (local.x * scale).round() as i32;
                        let py = ((bounds.size.height - local.y) * scale).round() as i32;
                        (px, py, inside)
                    };
                    if ev_win == self.window {
                        match ty {
                            1 => {
                                let (x, y, inside) =
                                    pt_to_client(loc_fn(ev, sel(b"locationInWindow\0")));
                                if inside {
                                    st.events.push(OsEvent::PointerDown { x, y });
                                }
                            }
                            2 => {
                                let (x, y, _) =
                                    pt_to_client(loc_fn(ev, sel(b"locationInWindow\0")));
                                st.events.push(OsEvent::PointerUp { x, y });
                            }
                            3 => {
                                let (_, _, inside) =
                                    pt_to_client(loc_fn(ev, sel(b"locationInWindow\0")));
                                if inside {
                                    st.events.push(OsEvent::RightDown);
                                }
                            }
                            4 => st.events.push(OsEvent::RightUp),
                            5 => {
                                let (x, y, inside) =
                                    pt_to_client(loc_fn(ev, sel(b"locationInWindow\0")));
                                st.cursor_in_view = inside;
                                st.events.push(OsEvent::PointerMove { x, y });
                            }
                            6 => {
                                let (x, y, _) =
                                    pt_to_client(loc_fn(ev, sel(b"locationInWindow\0")));
                                st.events.push(OsEvent::PointerMove { x, y });
                            }
                            22 => {
                                let (x, y, _) =
                                    pt_to_client(loc_fn(ev, sel(b"locationInWindow\0")));
                                let dx_raw = delta_fn(ev, sel(b"scrollingDeltaX\0"));
                                let dy_raw = delta_fn(ev, sel(b"scrollingDeltaY\0"));
                                let precise = msg_bool_ret(ev, sel(b"hasPreciseScrollingDeltas\0"));
                                if precise {
                                    let sx =
                                        accumulate_precise_scroll(&mut st.scroll_accum_x, dx_raw);
                                    let sy =
                                        accumulate_precise_scroll(&mut st.scroll_accum_y, dy_raw);
                                    if sx != 0 || sy != 0 {
                                        st.events.push(OsEvent::Wheel {
                                            x: Some(x),
                                            y: Some(y),
                                            dx: -sx,
                                            dy: -sy,
                                        });
                                    }
                                } else if dx_raw.abs() >= 0.1 || dy_raw.abs() >= 0.1 {
                                    let sx = if dx_raw.abs() >= 0.1 {
                                        -(dx_raw.signum() as i32) * 36
                                    } else {
                                        0
                                    };
                                    let sy = if dy_raw.abs() >= 0.1 {
                                        -(dy_raw.signum() as i32) * 36
                                    } else {
                                        0
                                    };
                                    st.events.push(OsEvent::Wheel {
                                        x: Some(x),
                                        y: Some(y),
                                        dx: sx,
                                        dy: sy,
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                    msg_set_id(self.app, sel(b"sendEvent:\0"), ev);
                }
                if st.cursor_in_view && !self.window.is_null() && !self.view.is_null() {
                    let bounds = msg_rect(self.view, sel(b"bounds\0"));
                    let scale = st.backing_scale.max(1.0);
                    let win_pt = loc_fn(self.window, sel(b"mouseLocationOutsideOfEventStream\0"));
                    let local = convert_pt_fn(
                        self.view,
                        sel(b"convertPoint:fromView:\0"),
                        win_pt,
                        core::ptr::null_mut(),
                    );
                    let inside = local.x >= 0.0
                        && local.y >= 0.0
                        && local.x <= bounds.size.width
                        && local.y <= bounds.size.height;
                    if !inside {
                        st.cursor_in_view = false;
                        let px = (local.x * scale).round() as i32;
                        let py = ((bounds.size.height - local.y) * scale).round() as i32;
                        st.events.push(OsEvent::PointerMove { x: px, y: py });
                    }
                }
            }
            if APP_TERMINATE_REQUESTED.swap(false, Ordering::SeqCst) {
                st.events.push(OsEvent::Closed);
            }
            out.append(&mut st.events);
        }

        pub(crate) fn wait_timeout(&mut self, timeout: Option<Duration>) {
            let _pool = AutoreleasePool::new();
            unsafe {
                let secs = timeout.map(|d| d.as_secs_f64()).unwrap_or(60.0);
                let date_fn: unsafe extern "C" fn(Id, Sel, f64) -> Id =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let date = date_fn(
                    cls(b"NSDate\0"),
                    sel(b"dateWithTimeIntervalSinceNow:\0"),
                    secs,
                );
                let next_fn: unsafe extern "C" fn(Id, Sel, u64, Id, Id, ObjCBool) -> Id =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let _ = next_fn(
                    self.app,
                    sel(b"nextEventMatchingMask:untilDate:inMode:dequeue:\0"),
                    NS_EVENT_MASK_ANY,
                    date,
                    kCFRunLoopDefaultMode,
                    to_objc_bool(false),
                );
            }
        }
    }

    impl Drop for PlatformWindow {
        fn drop(&mut self) {
            let _pool = AutoreleasePool::new();
            unsafe {
                let classes = classes();
                set_ptr_ivar(self.view, classes.view_state_offset, core::ptr::null_mut());
                set_ptr_ivar(
                    self.win_delegate,
                    classes.win_state_offset,
                    core::ptr::null_mut(),
                );
                msg_set_id(self.window, sel(b"setDelegate:\0"), core::ptr::null_mut());
                msg_set_id(self.app, sel(b"setDelegate:\0"), core::ptr::null_mut());
                msg_void(self.window, sel(b"close\0"));
                msg_void(self.view, sel(b"release\0"));
                msg_void(self.win_delegate, sel(b"release\0"));
                msg_void(self.app_delegate, sel(b"release\0"));
                drop(Box::from_raw(self.state));
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn autorelease_pool_and_srgb_cgimage_succeed() {
            let _pool = AutoreleasePool::new();
            let px = [0xFFFF_0000u32; 16];
            unsafe {
                let cf_data = CFDataCreate(
                    core::ptr::null_mut(),
                    px.as_ptr().cast(),
                    (px.len() * 4) as isize,
                );
                assert!(!cf_data.is_null());
                let dp = CGDataProviderCreateWithCFData(cf_data);
                CFRelease(cf_data);
                assert!(!dp.is_null());
                let cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
                assert!(!cs.is_null());
                let img = CGImageCreate(
                    4,
                    4,
                    8,
                    32,
                    16,
                    cs,
                    (2u32 << 12) | 6u32,
                    dp,
                    core::ptr::null(),
                    false,
                    0,
                );
                assert!(!img.is_null());
                CGImageRelease(img);
                CGColorSpaceRelease(cs);
                CGDataProviderRelease(dp);
                assert!(!kCAFilterNearest.is_null());
                assert!(!kCAGravityResizeAspect.is_null());
            }
        }

        #[test]
        fn objc_classes_and_ivar_roundtrip_work() {
            let _pool = AutoreleasePool::new();
            unsafe {
                let c = classes();
                let view = msg_id(msg_id(c.sim_view, sel(b"alloc\0")), sel(b"init\0"));
                assert!(!view.is_null());
                let proto = objc_getProtocol(b"NSTextInputClient\0".as_ptr().cast());
                assert!(!proto.is_null());
                let conforms: unsafe extern "C" fn(Id, Sel, *mut c_void) -> ObjCBool =
                    core::mem::transmute(objc_msgSend as *const c_void);
                assert_ne!(
                    conforms(view, sel(b"conformsToProtocol:\0"), proto),
                    to_objc_bool(false)
                );
                assert!(!msg_bool_ret(view, sel(b"hasMarkedText\0")));
                assert!(msg_bool_ret(view, sel(b"acceptsFirstResponder\0")));
                msg_void(view, sel(b"release\0"));
            }
        }

        #[test]
        fn cocoa_text_callbacks_preserve_a_composition_across_empty_preedit() {
            let _pool = AutoreleasePool::new();
            unsafe {
                let c = classes();
                let view = msg_id(msg_id(c.sim_view, sel(b"alloc\0")), sel(b"init\0"));
                let mut state = Box::new(MacState {
                    view,
                    ime_enabled: true,
                    ..MacState::default()
                });
                set_ptr_ivar(view, c.view_state_offset, &mut *state);
                let mark: unsafe extern "C" fn(Id, Sel, Id, NSRange, NSRange) =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let insert: unsafe extern "C" fn(Id, Sel, Id, NSRange) =
                    core::mem::transmute(objc_msgSend as *const c_void);
                let marked = sel(b"setMarkedText:selectedRange:replacementRange:\0");
                let inserted = sel(b"insertText:replacementRange:\0");
                let range = NSRange::default();
                for part in ["输", "", "输入"] {
                    mark(view, marked, ns_string(part), range, range);
                    assert_eq!(
                        msg_bool_ret(view, sel(b"hasMarkedText\0")),
                        !part.is_empty()
                    );
                }
                insert(view, inserted, ns_string("é🙂"), range);
                state.unmarked_key_down = true;
                insert(view, inserted, ns_string("Z"), range);
                state.unmarked_key_down = false;
                mark(view, marked, ns_string("换"), range, range);
                mark(view, marked, ns_string(""), range, range);
                msg_void(view, sel(b"unmarkText\0"));
                assert_eq!(
                    state.events,
                    [
                        OsEvent::ImeStart,
                        OsEvent::ImePreedit("输".into()),
                        OsEvent::ImePreedit(String::new()),
                        OsEvent::ImePreedit("输入".into()),
                        OsEvent::ImeCommit("é🙂".into()),
                        OsEvent::DirectText("Z".into()),
                        OsEvent::ImeStart,
                        OsEvent::ImePreedit("换".into()),
                        OsEvent::ImePreedit(String::new()),
                        OsEvent::ImeCancel,
                    ]
                );
                set_ptr_ivar(view, c.view_state_offset, core::ptr::null_mut());
                msg_void(view, sel(b"release\0"));
            }
        }

        #[test]
        fn keycode_pua_and_precise_scroll_accumulator() {
            assert_eq!(map_macos_keycode(0x31, false), Some(OsKey::Space));
            assert_eq!(map_macos_keycode(0x64, false), Some(OsKey::F(8)));
            assert_eq!(map_macos_keycode(0x7E, false), Some(OsKey::Up));
            assert!(!is_text_input_char('\u{F700}'));
            assert!(!is_text_input_char('\u{007F}'));
            assert!(is_text_input_char('中'));
            assert!(is_text_input_char(' '));

            let mut acc = 0.0;
            assert_eq!(accumulate_precise_scroll(&mut acc, 0.4), 0);
            assert_eq!(accumulate_precise_scroll(&mut acc, 0.7), 1);
            assert_eq!(accumulate_precise_scroll(&mut acc, -3.5), -3);
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
mod imp {
    use super::{ImeRect, OsEvent};
    use std::time::Duration;

    pub(crate) struct PlatformWindow;

    impl PlatformWindow {
        pub(crate) fn open(_: &str, _: u32, _: u32) -> Result<Self, String> {
            Err("native window backend is not supported on this target".into())
        }
        pub(crate) fn client_size(&self) -> (u32, u32) {
            (0, 0)
        }
        pub(crate) fn dpi_scale(&self) -> u32 {
            1
        }
        pub(crate) fn set_title(&mut self, _: &str) {}
        pub(crate) fn set_text_input_enabled(&mut self, _: bool) {}
        pub(crate) fn set_ime_area(&mut self, _: Option<ImeRect>) {}
        pub(crate) fn present(&mut self, _: &[u32], _: u32, _: u32) {}
        pub(crate) fn poll_events(&mut self, _: &mut Vec<OsEvent>) {}
        pub(crate) fn wait_timeout(&mut self, _: Option<Duration>) {}
    }
}
