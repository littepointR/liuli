use liuli_core::color::PixelFormat;
use liuli_core::geometry::{Point, Rect, Rotation};
use liuli_core::input::TouchPoint;

use crate::display::ByteWindowBus;

/// Low-level command + bulk pixel + delay interface implemented by SPI, QSPI, or parallel BSPs.
pub trait DisplayCmdBus {
    type Error;

    fn write_command(&mut self, cmd: u8, data: &[u8]) -> Result<(), Self::Error>;
    fn write_pixels(&mut self, bytes: &[u8]) -> Result<(), Self::Error>;
    fn delay_ms(&mut self, ms: u32);
}

/// Single display controller initialization command and optional payload bytes.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct InitCommand {
    pub cmd: u8,
    pub data: &'static [u8],
}

impl InitCommand {
    #[inline]
    pub const fn new(cmd: u8, data: &'static [u8]) -> Self {
        Self { cmd, data }
    }
}

fn write_init_commands<B: DisplayCmdBus>(
    bus: &mut B,
    cmds: &'static [InitCommand],
) -> Result<(), B::Error> {
    for c in cmds {
        bus.write_command(c.cmd, c.data)?;
    }
    Ok(())
}

/// Geometry and panel orientation descriptor shared across MIPI-DCS display controllers.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct PanelConfig {
    pub width: u16,
    pub height: u16,
    pub x_offset: u16,
    pub y_offset: u16,
    pub rotation: Rotation,
    pub bgr: bool,
    pub invert: bool,
    pub pixel_format: Option<PixelFormat>,
}

impl PanelConfig {
    #[inline]
    pub const fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            rotation: Rotation::Deg0,
            bgr: false,
            invert: false,
            pixel_format: None,
        }
    }

    #[inline]
    pub const fn with_offset(mut self, x_offset: u16, y_offset: u16) -> Self {
        self.x_offset = x_offset;
        self.y_offset = y_offset;
        self
    }

    #[inline]
    pub const fn with_rotation(mut self, rotation: Rotation) -> Self {
        self.rotation = rotation;
        self
    }

    #[inline]
    pub const fn with_bgr(mut self, bgr: bool) -> Self {
        self.bgr = bgr;
        self
    }

    #[inline]
    pub const fn with_invert(mut self, invert: bool) -> Self {
        self.invert = invert;
        self
    }

    #[inline]
    pub const fn with_pixel_format(mut self, format: PixelFormat) -> Self {
        self.pixel_format = Some(format);
        self
    }
}

#[derive(Copy, Clone)]
struct ControllerSpec {
    madctl_by_rot: [u8; 4],
    init_cmds: &'static [(u8, &'static [u8], u32)],
    ramwr_cmd: u8,
    default_format: PixelFormat,
}

const MADCTL_DEFAULT: [u8; 4] = [0x00, 0x60, 0xC0, 0xA0];
const MADCTL_ILI9341: [u8; 4] = [0x40, 0x20, 0x80, 0xE0];

const ST7789_SPEC: ControllerSpec = ControllerSpec {
    madctl_by_rot: MADCTL_DEFAULT,
    init_cmds: &[
        (0x01, &[], 120),                           // SWRESET
        (0x11, &[], 120),                           // SLPOUT
        (0x3A, &[0x55], 0),                         // COLMOD RGB565 16-bit
        (0xB2, &[0x0C, 0x0C, 0x00, 0x33, 0x33], 0), // PORCTRL
        (0xB7, &[0x35], 0),                         // GCTRL
        (0xBB, &[0x19], 0),                         // VCOMS
        (0x13, &[], 0),                             // NORON
        (0x29, &[], 20),                            // DISPON
    ],
    ramwr_cmd: 0x2C,
    default_format: PixelFormat::Rgb565Be,
};

const ILI9341_SPEC: ControllerSpec = ControllerSpec {
    madctl_by_rot: MADCTL_ILI9341,
    init_cmds: &[
        (0x01, &[], 100), // SWRESET
        (0x11, &[], 120), // SLPOUT
        (0xCB, &[0x39, 0x2C, 0x00, 0x34, 0x02], 0),
        (0xCF, &[0x00, 0xC1, 0x30], 0),
        (0xE8, &[0x85, 0x00, 0x78], 0),
        (0xC0, &[0x23], 0), // PWCTRL1
        (0xC1, &[0x10], 0), // PWCTRL2
        (0x3A, &[0x55], 0), // COLMOD RGB565
        (0x29, &[], 20),    // DISPON
    ],
    ramwr_cmd: 0x2C,
    default_format: PixelFormat::Rgb565Be,
};

const ILI9488_SPEC: ControllerSpec = ControllerSpec {
    madctl_by_rot: MADCTL_ILI9341,
    init_cmds: &[
        (0x01, &[], 100),         // SWRESET
        (0x11, &[], 120),         // SLPOUT
        (0xC0, &[0x17, 0x15], 0), // PWCTRL1
        (0xC1, &[0x41], 0),       // PWCTRL2
        (0x3A, &[0x66], 0),       // COLMOD 18-bit RGB666 for SPI
        (0x29, &[], 20),          // DISPON
    ],
    ramwr_cmd: 0x2C,
    default_format: PixelFormat::Rgb666,
};

const GC9A01_SPEC: ControllerSpec = ControllerSpec {
    madctl_by_rot: MADCTL_DEFAULT,
    init_cmds: &[
        (0xEF, &[], 0),
        (0xEB, &[0x14], 0),
        (0xFE, &[], 0),
        (0xEF, &[], 0),
        (0x3A, &[0x05], 0), // COLMOD 16-bit RGB565
        (0x11, &[], 120),   // SLPOUT
        (0x29, &[], 20),    // DISPON
    ],
    ramwr_cmd: 0x2C,
    default_format: PixelFormat::Rgb565Be,
};

const RM67162_SPEC: ControllerSpec = ControllerSpec {
    madctl_by_rot: MADCTL_DEFAULT,
    init_cmds: &[
        (0x11, &[], 120),   // SLPOUT
        (0x3A, &[0x55], 0), // COLMOD RGB565 16-bit
        (0x53, &[0x20], 0), // WRCTRLD brightness control enabled
        (0x51, &[0xFF], 0), // WRDISBV max brightness
        (0x29, &[], 20),    // DISPON
    ],
    ramwr_cmd: 0x2C,
    default_format: PixelFormat::Rgb565Be,
};

struct MipiDcsPanel<B> {
    bus: B,
    cfg: PanelConfig,
    spec: ControllerSpec,
    init_override: Option<&'static [InitCommand]>,
    extra_init: &'static [InitCommand],
}

impl<B> MipiDcsPanel<B> {
    #[inline]
    const fn new(bus: B, cfg: PanelConfig, spec: ControllerSpec) -> Self {
        Self {
            bus,
            cfg,
            spec,
            init_override: None,
            extra_init: &[],
        }
    }

    #[inline]
    fn bounds(&self) -> Rect {
        let logical = self
            .cfg
            .rotation
            .logical_size(liuli_core::geometry::Size::new(
                u32::from(self.cfg.width),
                u32::from(self.cfg.height),
            ));
        Rect::new(0, 0, logical.width, logical.height)
    }
}

impl<B: DisplayCmdBus> MipiDcsPanel<B> {
    fn pixel_format(&self) -> PixelFormat {
        self.cfg.pixel_format.unwrap_or(self.spec.default_format)
    }

    fn madctl_byte(&self, rot: Rotation) -> u8 {
        let base = self.spec.madctl_by_rot[rot as usize];
        if self.cfg.bgr != self.pixel_format().is_bgr() {
            base | 0x08
        } else {
            base
        }
    }

    fn init(&mut self) -> Result<(), B::Error> {
        if let Some(cmds) = self.init_override {
            write_init_commands(&mut self.bus, cmds)?;
        } else {
            for &(cmd, data, delay) in self.spec.init_cmds {
                if cmd == 0x3A
                    && let Some(fmt) = self.cfg.pixel_format
                    && let Some(colmod) = fmt.mipi_colmod()
                {
                    let byte = if matches!(data, [0x05] | [0x06]) {
                        colmod & 0x0F
                    } else {
                        colmod
                    };
                    self.bus.write_command(cmd, &[byte])?;
                } else {
                    self.bus.write_command(cmd, data)?;
                }
                if delay > 0 {
                    self.bus.delay_ms(delay);
                }
            }
            let inv_cmd = if self.cfg.invert { 0x21 } else { 0x20 };
            self.bus.write_command(inv_cmd, &[])?;
            self.set_rotation(self.cfg.rotation)?;
        }
        write_init_commands(&mut self.bus, self.extra_init)
    }

    fn set_rotation(&mut self, rotation: Rotation) -> Result<(), B::Error> {
        self.cfg.rotation = rotation;
        let val = self.madctl_byte(rotation);
        self.bus.write_command(0x36, &[val])
    }

    fn set_window(&mut self, rect: Rect) -> Result<(), B::Error> {
        if rect.is_empty() {
            return Ok(());
        }
        let (x_off, y_off) = match self.cfg.rotation {
            Rotation::Deg0 | Rotation::Deg180 => (self.cfg.x_offset, self.cfg.y_offset),
            Rotation::Deg90 | Rotation::Deg270 => (self.cfg.y_offset, self.cfg.x_offset),
        };
        let x0 = (rect.x.max(0) as u16).saturating_add(x_off);
        let y0 = (rect.y.max(0) as u16).saturating_add(y_off);
        let x1 = x0.saturating_add((rect.w.saturating_sub(1)).min(u32::from(u16::MAX)) as u16);
        let y1 = y0.saturating_add((rect.h.saturating_sub(1)).min(u32::from(u16::MAX)) as u16);
        let x_bytes = [(x0 >> 8) as u8, x0 as u8, (x1 >> 8) as u8, x1 as u8];
        let y_bytes = [(y0 >> 8) as u8, y0 as u8, (y1 >> 8) as u8, y1 as u8];
        self.bus.write_command(0x2A, &x_bytes)?;
        self.bus.write_command(0x2B, &y_bytes)?;
        self.bus.write_command(self.spec.ramwr_cmd, &[])
    }
}

macro_rules! define_panel_driver {
    ($name:ident, $spec:expr, $doc:expr) => {
        #[doc = $doc]
        pub struct $name<B> {
            inner: MipiDcsPanel<B>,
        }

        impl<B> $name<B> {
            #[inline]
            pub const fn new(bus: B, cfg: PanelConfig) -> Self {
                Self {
                    inner: MipiDcsPanel::new(bus, cfg, $spec),
                }
            }

            #[inline]
            pub const fn with_init_override(mut self, cmds: &'static [InitCommand]) -> Self {
                self.inner.init_override = Some(cmds);
                self
            }

            #[inline]
            pub const fn with_extra_init(mut self, cmds: &'static [InitCommand]) -> Self {
                self.inner.extra_init = cmds;
                self
            }

            #[inline]
            pub fn bounds(&self) -> Rect {
                self.inner.bounds()
            }

            #[inline]
            pub fn config(&self) -> &PanelConfig {
                &self.inner.cfg
            }

            #[inline]
            pub fn pixel_format(&self) -> PixelFormat {
                self.inner
                    .cfg
                    .pixel_format
                    .unwrap_or(self.inner.spec.default_format)
            }

            #[inline]
            pub fn bus(&self) -> &B {
                &self.inner.bus
            }

            #[inline]
            pub fn bus_mut(&mut self) -> &mut B {
                &mut self.inner.bus
            }

            #[inline]
            pub fn into_bus(self) -> B {
                self.inner.bus
            }
        }

        impl<B: DisplayCmdBus> $name<B> {
            #[inline]
            pub fn init(&mut self) -> Result<(), B::Error> {
                self.inner.init()
            }

            #[inline]
            pub fn set_rotation(&mut self, rotation: Rotation) -> Result<(), B::Error> {
                self.inner.set_rotation(rotation)
            }

            #[inline]
            pub fn set_window(&mut self, rect: Rect) -> Result<(), B::Error> {
                self.inner.set_window(rect)
            }
        }

        impl<B: DisplayCmdBus> ByteWindowBus for $name<B> {
            type Error = B::Error;

            #[inline]
            fn set_window(&mut self, rect: Rect) -> Result<(), Self::Error> {
                self.inner.set_window(rect)
            }

            #[inline]
            fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
                self.inner.bus.write_pixels(bytes)
            }
        }
    };
}

define_panel_driver!(
    St7789,
    ST7789_SPEC,
    "Turnkey ST7789 TFT controller driver implementing [`ByteWindowBus`]."
);
define_panel_driver!(
    Ili9341,
    ILI9341_SPEC,
    "Turnkey ILI9341 TFT controller driver implementing [`ByteWindowBus`]."
);
define_panel_driver!(
    Ili9488,
    ILI9488_SPEC,
    "Turnkey ILI9488 18-bit SPI/parallel TFT controller driver implementing [`ByteWindowBus`]."
);
define_panel_driver!(
    Gc9a01,
    GC9A01_SPEC,
    "Turnkey GC9A01 round TFT controller driver implementing [`ByteWindowBus`]."
);
define_panel_driver!(
    Rm67162,
    RM67162_SPEC,
    "Turnkey RM67162 QSPI AMOLED controller driver implementing [`ByteWindowBus`]."
);

impl<B: DisplayCmdBus> Rm67162<B> {
    /// Set AMOLED panel display brightness (`0..=255`) via MIPI-DCS `WRDISBV` (`0x51`).
    #[inline]
    pub fn set_brightness(&mut self, brightness: u8) -> Result<(), B::Error> {
        self.inner.bus.write_command(0x51, &[brightness])
    }
}

/// GT911 capacitive touch packet parser (status register `0x814E` + 8-byte point records at `0x8150`).
pub struct Gt911Decoder;

impl Gt911Decoder {
    pub const STATUS_REG: u16 = 0x814E;
    pub const POINTS_REG: u16 = 0x8150;
    pub const POINT_STRIDE: usize = 8;

    /// Returns `Some(count)` when buffer-ready bit `0x80` is set, or `None` if frame is not ready yet.
    pub fn decode(status: u8, points_buf: &[u8], out: &mut [TouchPoint]) -> Option<usize> {
        if (status & 0x80) == 0 {
            return None;
        }
        let raw_count = usize::from(status & 0x0F);
        if raw_count > 10 {
            return None;
        }
        let touches = raw_count
            .min(points_buf.len() / Self::POINT_STRIDE)
            .min(out.len());
        let mut written = 0usize;
        let mut seen_ids = 0u16;
        for i in 0..touches {
            let p = &points_buf[i * Self::POINT_STRIDE..(i + 1) * Self::POINT_STRIDE];
            let id = p[0] & 0x0F;
            let bit = 1u16 << id;
            if (seen_ids & bit) != 0 {
                continue;
            }
            seen_ids |= bit;
            let x = i32::from(u16::from_le_bytes([p[1], p[2]]));
            let y = i32::from(u16::from_le_bytes([p[3], p[4]]));
            out[written] = TouchPoint::new(id, Point::new(x, y));
            written += 1;
        }
        Some(written)
    }
}

/// FocalTech FT3168 / FT6x36 capacitive touch decoder starting at register `0x02` (`TD_STATUS`).
pub struct Ft3168Decoder;

impl Ft3168Decoder {
    pub const TD_STATUS_REG: u8 = 0x02;
    pub const POINT_STRIDE: usize = 6;

    pub fn decode(buf: &[u8], out: &mut [TouchPoint]) -> usize {
        let Some(&status) = buf.first() else {
            return 0;
        };
        let count = usize::from(status & 0x0F);
        let available = buf.len().saturating_sub(1) / Self::POINT_STRIDE;
        let limit = count.min(available);
        let mut written = 0usize;
        let mut seen_ids = 0u16;
        for i in 0..limit {
            if written >= out.len() {
                break;
            }
            let p = &buf[1 + i * Self::POINT_STRIDE..1 + (i + 1) * Self::POINT_STRIDE];
            let event = p[0] >> 6;
            // 0 = Press Down, 2 = Contact; 1 = Lift Up, 3 = Reserved (skip so TouchTracker emits PointerUp).
            if event == 1 || event == 3 {
                continue;
            }
            let id = p[2] >> 4;
            if id < 16 {
                let bit = 1u16 << id;
                if (seen_ids & bit) != 0 {
                    continue;
                }
                seen_ids |= bit;
            }
            let x = i32::from((u16::from(p[0] & 0x0F) << 8) | u16::from(p[1]));
            let y = i32::from((u16::from(p[2] & 0x0F) << 8) | u16::from(p[3]));
            out[written] = TouchPoint::new(id, Point::new(x, y));
            written += 1;
        }
        written
    }

    /// Decode FT3168 touch points and clamp active panel bezel coordinates into `width x height`.
    pub fn decode_clamped(buf: &[u8], width: u32, height: u32, out: &mut [TouchPoint]) -> usize {
        let written = Self::decode(buf, out);
        let max_x = width.saturating_sub(1).min(i32::MAX as u32) as i32;
        let max_y = height.saturating_sub(1).min(i32::MAX as u32) as i32;
        for pt in &mut out[..written] {
            let x = if width > 0 {
                pt.pos.x.clamp(0, max_x)
            } else {
                0
            };
            let y = if height > 0 {
                pt.pos.y.clamp(0, max_y)
            } else {
                0
            };
            pt.pos = Point::new(x, y);
        }
        written
    }
}

/// CST816S/D/T single-point capacitive touch packet decoder (registers `0x01..=0x06`).
pub struct Cst816Decoder;

impl Cst816Decoder {
    pub const START_REG: u8 = 0x01;

    pub fn decode(buf: &[u8; 6]) -> Option<TouchPoint> {
        let finger_num = buf[1] & 0x0F;
        if finger_num == 0 || finger_num > 2 {
            return None;
        }
        let event = buf[2] >> 6;
        if matches!(event, 1 | 3) {
            return None;
        }
        let x = i32::from((u16::from(buf[2] & 0x0F) << 8) | u16::from(buf[3]));
        let y = i32::from((u16::from(buf[4] & 0x0F) << 8) | u16::from(buf[5]));
        Some(TouchPoint::new(0, Point::new(x, y)))
    }
}

/// Pure fixed-point resistive touch calibrator (2-point axis-aligned or 3-point affine) for XPT2046.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Xpt2046Calibrator {
    ax: i128,
    bx: i128,
    cx: i128,
    ay: i128,
    by: i128,
    cy: i128,
    det: i128,
}

impl Xpt2046Calibrator {
    /// Axis-aligned calibration mapping two opposite raw ADC samples `[min, max]` to display points.
    pub fn from_two_points(
        raw_a: (u16, u16),
        raw_b: (u16, u16),
        screen_a: Point,
        screen_b: Point,
    ) -> Option<Self> {
        let dx_raw = i128::from(raw_b.0) - i128::from(raw_a.0);
        let dy_raw = i128::from(raw_b.1) - i128::from(raw_a.1);
        let det = dx_raw.checked_mul(dy_raw)?;
        if det == 0 {
            return None;
        }
        let dx_scr = i128::from(screen_b.x) - i128::from(screen_a.x);
        let dy_scr = i128::from(screen_b.y) - i128::from(screen_a.y);
        let ax = dx_scr * dy_raw;
        let cx = i128::from(screen_a.x) * det - i128::from(raw_a.0) * ax;
        let by = dy_scr * dx_raw;
        let cy = i128::from(screen_a.y) * det - i128::from(raw_a.1) * by;
        Some(Self {
            ax,
            bx: 0,
            cx,
            ay: 0,
            by,
            cy,
            det,
        })
    }

    /// Full 3-point affine calibration solving linear ADC `(x, y)` -> display `(x, y)` with rotation/skew.
    pub fn from_three_points(raw: [(u16, u16); 3], screen: [Point; 3]) -> Option<Self> {
        let x0 = i128::from(raw[0].0);
        let y0 = i128::from(raw[0].1);
        let x1 = i128::from(raw[1].0);
        let y1 = i128::from(raw[1].1);
        let x2 = i128::from(raw[2].0);
        let y2 = i128::from(raw[2].1);

        let det = (x0 - x2) * (y1 - y2) - (x1 - x2) * (y0 - y2);
        if det == 0 {
            return None;
        }

        let sx0 = i128::from(screen[0].x);
        let sx1 = i128::from(screen[1].x);
        let sx2 = i128::from(screen[2].x);
        let ax = (sx0 - sx2) * (y1 - y2) - (sx1 - sx2) * (y0 - y2);
        let bx = (x0 - x2) * (sx1 - sx2) - (sx0 - sx2) * (x1 - x2);
        let cx =
            y0 * (x2 * sx1 - x1 * sx2) + y1 * (x0 * sx2 - x2 * sx0) + y2 * (x1 * sx0 - x0 * sx1);

        let sy0 = i128::from(screen[0].y);
        let sy1 = i128::from(screen[1].y);
        let sy2 = i128::from(screen[2].y);
        let ay = (sy0 - sy2) * (y1 - y2) - (sy1 - sy2) * (y0 - y2);
        let by = (x0 - x2) * (sy1 - sy2) - (sy0 - sy2) * (x1 - x2);
        let cy =
            y0 * (x2 * sy1 - x1 * sy2) + y1 * (x0 * sy2 - x2 * sy0) + y2 * (x1 * sy0 - x0 * sy1);

        Some(Self {
            ax,
            bx,
            cx,
            ay,
            by,
            cy,
            det,
        })
    }

    #[inline]
    pub fn map(&self, raw_x: u16, raw_y: u16) -> Point {
        let rx = i128::from(raw_x);
        let ry = i128::from(raw_y);
        let num_x = self.ax * rx + self.bx * ry + self.cx;
        let num_y = self.ay * rx + self.by * ry + self.cy;
        let sign = self.det.signum();
        let den = self.det.abs();
        let x = ((num_x * sign + den / 2 * num_x.signum() * sign) / den)
            .clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32;
        let y = ((num_y * sign + den / 2 * num_y.signum() * sign) / den)
            .clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32;
        Point::new(x, y)
    }
}

#[inline]
fn diff_page_span<const W: usize>(old: &[u8; W], new: &[u8; W]) -> Option<(usize, usize)> {
    let first = (0..W).find(|&i| old[i] != new[i])?;
    let last = (first + 1..W).rfind(|&i| old[i] != new[i]).unwrap_or(first);
    Some((first, last + 1))
}

#[inline]
fn rgb565_word_is_on(word: u16, threshold: u8) -> bool {
    let r5 = (word >> 11) & 0x1F;
    let g6 = (word >> 5) & 0x3F;
    let b5 = word & 0x1F;
    let r = (r5 << 3) | (r5 >> 2);
    let g = (g6 << 2) | (g6 >> 4);
    let b = (b5 << 3) | (b5 >> 2);
    let luma = (54 * u32::from(r) + 183 * u32::from(g) + 19 * u32::from(b) + 128) >> 8;
    luma >= u32::from(threshold)
}

fn emit_mono_page_span<B: DisplayCmdBus>(
    bus: &mut B,
    page: u8,
    col_with_offset: u8,
    data: &[u8],
) -> Result<(), B::Error> {
    if data.is_empty() {
        return Ok(());
    }
    bus.write_command(0xB0 | (page & 0x0F), &[])?;
    bus.write_command(col_with_offset & 0x0F, &[])?;
    bus.write_command(0x10 | ((col_with_offset >> 4) & 0x0F), &[])?;
    bus.write_pixels(data)
}

fn flush_rgb565_band_paged<B: DisplayCmdBus>(
    bus: &mut B,
    max_w: u16,
    max_h: u16,
    col_offset: u8,
    rect: Rect,
    pixels: &[u16],
    page_buf: &mut [u8],
    threshold: u8,
) -> Result<(), B::Error> {
    let vis = rect.intersect(Rect::new(0, 0, u32::from(max_w), u32::from(max_h)));
    if vis.is_empty() {
        return Ok(());
    }
    let vis_w = vis.w as usize;
    if vis_w == 0 || page_buf.is_empty() {
        return Ok(());
    }
    let src_stride = rect.w as usize;
    let skip_x = (vis.x - rect.x) as usize;
    let skip_y = (vis.y - rect.y) as usize;
    let start_page = (vis.y as usize) / 8;
    let end_page = (vis.y as usize + vis.h as usize).div_ceil(8);
    let base_col = (vis.x as u8).saturating_add(col_offset);
    let chunk_cap = page_buf.len();

    for page in start_page..end_page {
        let py0 = page * 8;
        let row_lo = (vis.y as usize).saturating_sub(py0);
        let row_hi = (vis.y as usize + vis.h as usize).saturating_sub(py0).min(8);
        let mut col_off = 0usize;
        while col_off < vis_w {
            let chunk = (vis_w - col_off).min(chunk_cap);
            let slice = &mut page_buf[..chunk];
            slice.fill(0);
            for yy in row_lo..row_hi {
                let gy = py0 + yy;
                let ry = gy - (vis.y as usize) + skip_y;
                let row_base = ry
                    .saturating_mul(src_stride)
                    .saturating_add(skip_x + col_off);
                let bit = 1u8 << yy;
                for (dx, dst) in slice.iter_mut().enumerate() {
                    if let Some(&word) = pixels.get(row_base + dx)
                        && rgb565_word_is_on(word, threshold)
                    {
                        *dst |= bit;
                    }
                }
            }
            let start_col = base_col.saturating_add(col_off.min(usize::from(u8::MAX)) as u8);
            emit_mono_page_span(bus, page as u8, start_col, slice)?;
            col_off += chunk;
        }
    }
    Ok(())
}

/// Turnkey SSD1306 1-bit monochrome page-addressed OLED driver (`128x64` / `128x32`).
pub struct Ssd1306<B> {
    bus: B,
    width: u16,
    height: u16,
    flip_h: bool,
    flip_v: bool,
    invert: bool,
    contrast: u8,
    init_override: Option<&'static [InitCommand]>,
    extra_init: &'static [InitCommand],
}

impl<B> Ssd1306<B> {
    #[inline]
    pub const fn new(bus: B, width: u16, height: u16) -> Self {
        Self {
            bus,
            width,
            height,
            flip_h: false,
            flip_v: false,
            invert: false,
            contrast: 0xCF,
            init_override: None,
            extra_init: &[],
        }
    }

    #[inline]
    pub const fn with_init_override(mut self, cmds: &'static [InitCommand]) -> Self {
        self.init_override = Some(cmds);
        self
    }

    #[inline]
    pub const fn with_extra_init(mut self, cmds: &'static [InitCommand]) -> Self {
        self.extra_init = cmds;
        self
    }

    #[inline]
    pub const fn with_flip(mut self, flip_h: bool, flip_v: bool) -> Self {
        self.flip_h = flip_h;
        self.flip_v = flip_v;
        self
    }

    #[inline]
    pub const fn with_invert(mut self, invert: bool) -> Self {
        self.invert = invert;
        self
    }

    #[inline]
    pub const fn with_contrast(mut self, contrast: u8) -> Self {
        self.contrast = contrast;
        self
    }

    #[inline]
    pub fn bus(&self) -> &B {
        &self.bus
    }

    #[inline]
    pub fn bus_mut(&mut self) -> &mut B {
        &mut self.bus
    }

    #[inline]
    pub fn into_bus(self) -> B {
        self.bus
    }
}

impl<B: DisplayCmdBus> Ssd1306<B> {
    /// Initialize the SSD1306 in page-addressing mode (`0x20, 0x02`) with internal charge pump.
    pub fn init(&mut self) -> Result<(), B::Error> {
        if let Some(cmds) = self.init_override {
            write_init_commands(&mut self.bus, cmds)?;
        } else {
            let mux = self.height.saturating_sub(1).min(63) as u8;
            let com_pins = if self.height <= 32 { 0x02 } else { 0x12 };
            let seg_remap = if self.flip_h { 0xA0 } else { 0xA1 };
            let com_scan = if self.flip_v { 0xC0 } else { 0xC8 };
            let inv_cmd = if self.invert { 0xA7 } else { 0xA6 };
            let cmds = [
                0xAE,
                0xD5,
                0x80,
                0xA8,
                mux,
                0xD3,
                0x00,
                0x40,
                0x8D,
                0x14,
                0x20,
                0x02,
                seg_remap,
                com_scan,
                0xDA,
                com_pins,
                0x81,
                self.contrast,
                0xD9,
                0xF1,
                0xDB,
                0x40,
                0xA4,
                inv_cmd,
                0xAF,
            ];
            for c in cmds {
                self.bus.write_command(c, &[])?;
            }
        }
        write_init_commands(&mut self.bus, self.extra_init)
    }

    #[inline]
    pub fn set_contrast(&mut self, contrast: u8) -> Result<(), B::Error> {
        self.contrast = contrast;
        self.bus.write_command(0x81, &[])?;
        self.bus.write_command(contrast, &[])
    }

    #[inline]
    pub fn set_invert(&mut self, invert: bool) -> Result<(), B::Error> {
        self.invert = invert;
        self.bus
            .write_command(if invert { 0xA7 } else { 0xA6 }, &[])
    }

    /// Flush every page of a column-major 1-bit framebuffer (`PAGES * W` bytes).
    pub fn flush_pages<const W: usize, const P: usize>(
        &mut self,
        pages: &[[u8; W]; P],
    ) -> Result<(), B::Error> {
        for (page, row) in pages.iter().enumerate() {
            let n = row.len().min(usize::from(self.width));
            emit_mono_page_span(&mut self.bus, page as u8, 0, &row[..n])?;
        }
        Ok(())
    }

    /// Flush only dirty column ranges per page compared against `prev`.
    pub fn flush_pages_diff<const W: usize, const P: usize>(
        &mut self,
        prev: &[[u8; W]; P],
        next: &[[u8; W]; P],
    ) -> Result<usize, B::Error> {
        let mut bytes_sent = 0usize;
        for (page, (old, new)) in prev.iter().zip(next.iter()).enumerate() {
            if let Some((x0, x1)) = diff_page_span(old, new) {
                let end = x1.min(usize::from(self.width));
                if x0 < end {
                    let span = &new[x0..end];
                    emit_mono_page_span(&mut self.bus, page as u8, x0 as u8, span)?;
                    bytes_sent += span.len();
                }
            }
        }
        Ok(bytes_sent)
    }

    #[inline]
    pub const fn y_align(&self) -> u32 {
        8
    }

    #[inline]
    pub fn as_sink<'d, 'p>(
        &'d mut self,
        page_buf: &'p mut [u8],
        luma_threshold: u8,
    ) -> PagedMonoSink<'d, 'p, Self> {
        PagedMonoSink::new(self, page_buf, luma_threshold)
    }

    /// Convert an RGB565 band rectangle (ideally `BAND_HEIGHT = 8`) directly to SSD1306 pages.
    #[inline]
    pub fn flush_rgb565_band(
        &mut self,
        rect: Rect,
        pixels: &[u16],
        page_buf: &mut [u8],
        luma_threshold: u8,
    ) -> Result<(), B::Error> {
        flush_rgb565_band_paged(
            &mut self.bus,
            self.width,
            self.height,
            0,
            rect,
            pixels,
            page_buf,
            luma_threshold,
        )
    }

    #[cfg(feature = "mono")]
    #[inline]
    pub fn flush_mono_frame<const W: usize, const P: usize>(
        &mut self,
        frame: &crate::mono::MonoFrame<W, P>,
    ) -> Result<(), B::Error> {
        self.flush_pages(&frame.0)
    }

    #[cfg(feature = "mono")]
    #[inline]
    pub fn flush_mono_diff<const W: usize, const P: usize>(
        &mut self,
        prev: &crate::mono::MonoFrame<W, P>,
        next: &crate::mono::MonoFrame<W, P>,
    ) -> Result<usize, B::Error> {
        self.flush_pages_diff(&prev.0, &next.0)
    }
}

/// Turnkey SH1106 1-bit OLED driver (`128x64` inside `132x64` RAM with configurable `col_offset = 2`).
pub struct Sh1106<B> {
    bus: B,
    width: u16,
    height: u16,
    col_offset: u8,
    contrast: u8,
    init_override: Option<&'static [InitCommand]>,
    extra_init: &'static [InitCommand],
}

impl<B> Sh1106<B> {
    #[inline]
    pub const fn new(bus: B, width: u16, height: u16) -> Self {
        Self {
            bus,
            width,
            height,
            col_offset: 2,
            contrast: 0x80,
            init_override: None,
            extra_init: &[],
        }
    }

    #[inline]
    pub const fn with_init_override(mut self, cmds: &'static [InitCommand]) -> Self {
        self.init_override = Some(cmds);
        self
    }

    #[inline]
    pub const fn with_extra_init(mut self, cmds: &'static [InitCommand]) -> Self {
        self.extra_init = cmds;
        self
    }

    #[inline]
    pub const fn with_col_offset(mut self, col_offset: u8) -> Self {
        self.col_offset = col_offset;
        self
    }

    #[inline]
    pub fn bus(&self) -> &B {
        &self.bus
    }

    #[inline]
    pub fn into_bus(self) -> B {
        self.bus
    }
}

impl<B: DisplayCmdBus> Sh1106<B> {
    pub fn init(&mut self) -> Result<(), B::Error> {
        if let Some(cmds) = self.init_override {
            write_init_commands(&mut self.bus, cmds)?;
        } else {
            let cmds = [
                0xAE,
                0x02,
                0x10,
                0x40,
                0xB0,
                0x81,
                self.contrast,
                0xA1,
                0xA6,
                0xA8,
                self.height.saturating_sub(1).min(63) as u8,
                0xAD,
                0x8B,
                0x32,
                0xC8,
                0xD3,
                0x00,
                0xD5,
                0x80,
                0xD9,
                0x1F,
                0xDA,
                0x12,
                0xDB,
                0x40,
                0xAF,
            ];
            for c in cmds {
                self.bus.write_command(c, &[])?;
            }
        }
        write_init_commands(&mut self.bus, self.extra_init)
    }

    pub fn flush_pages_diff<const W: usize, const P: usize>(
        &mut self,
        prev: &[[u8; W]; P],
        next: &[[u8; W]; P],
    ) -> Result<usize, B::Error> {
        let mut sent = 0usize;
        for (page, (old, new)) in prev.iter().zip(next.iter()).enumerate() {
            if let Some((x0, x1)) = diff_page_span(old, new) {
                let end = x1.min(usize::from(self.width));
                if x0 < end {
                    let span = &new[x0..end];
                    emit_mono_page_span(
                        &mut self.bus,
                        page as u8,
                        (x0 as u8).saturating_add(self.col_offset),
                        span,
                    )?;
                    sent += span.len();
                }
            }
        }
        Ok(sent)
    }

    #[inline]
    pub const fn y_align(&self) -> u32 {
        8
    }

    #[inline]
    pub fn as_sink<'d, 'p>(
        &'d mut self,
        page_buf: &'p mut [u8],
        luma_threshold: u8,
    ) -> PagedMonoSink<'d, 'p, Self> {
        PagedMonoSink::new(self, page_buf, luma_threshold)
    }

    #[inline]
    pub fn flush_rgb565_band(
        &mut self,
        rect: Rect,
        pixels: &[u16],
        page_buf: &mut [u8],
        luma_threshold: u8,
    ) -> Result<(), B::Error> {
        flush_rgb565_band_paged(
            &mut self.bus,
            self.width,
            self.height,
            self.col_offset,
            rect,
            pixels,
            page_buf,
            luma_threshold,
        )
    }
}

/// Turnkey ST7565 industrial COG FSTN monochrome LCD driver (`128x64`).
pub struct St7565<B> {
    bus: B,
    width: u16,
    height: u16,
    contrast: u8,
    col_offset: u8,
    init_override: Option<&'static [InitCommand]>,
    extra_init: &'static [InitCommand],
}

impl<B> St7565<B> {
    #[inline]
    pub const fn new(bus: B, width: u16, height: u16) -> Self {
        Self {
            bus,
            width,
            height,
            contrast: 0x18,
            col_offset: 0,
            init_override: None,
            extra_init: &[],
        }
    }

    #[inline]
    pub const fn with_init_override(mut self, cmds: &'static [InitCommand]) -> Self {
        self.init_override = Some(cmds);
        self
    }

    #[inline]
    pub const fn with_extra_init(mut self, cmds: &'static [InitCommand]) -> Self {
        self.extra_init = cmds;
        self
    }

    #[inline]
    pub const fn with_contrast(mut self, contrast: u8) -> Self {
        self.contrast = contrast & 0x3F;
        self
    }

    #[inline]
    pub const fn with_col_offset(mut self, col_offset: u8) -> Self {
        self.col_offset = col_offset;
        self
    }

    #[inline]
    pub fn bus(&self) -> &B {
        &self.bus
    }

    #[inline]
    pub fn into_bus(self) -> B {
        self.bus
    }
}

impl<B: DisplayCmdBus> St7565<B> {
    pub fn init(&mut self) -> Result<(), B::Error> {
        if let Some(cmds) = self.init_override {
            write_init_commands(&mut self.bus, cmds)?;
        } else {
            let cmds = [
                0xE2, // Soft reset
                0xA2, // 1/9 bias
                0xA0, // ADC normal
                0xC8, // COM reverse
                0x26, // Regulator resistor ratio
                0x81, // Set electronic volume mode
                self.contrast,
                0x2C, // Power control: booster on
                0x2E, // + regulator on
                0x2F, // + follower on
                0x40, // Display start line 0
                0xAF, // Display ON
            ];
            for (i, &c) in cmds.iter().enumerate() {
                self.bus.write_command(c, &[])?;
                if i == 0 {
                    self.bus.delay_ms(5);
                }
            }
        }
        write_init_commands(&mut self.bus, self.extra_init)
    }

    pub fn flush_pages_diff<const W: usize, const P: usize>(
        &mut self,
        prev: &[[u8; W]; P],
        next: &[[u8; W]; P],
    ) -> Result<usize, B::Error> {
        let mut sent = 0usize;
        for (page, (old, new)) in prev.iter().zip(next.iter()).enumerate() {
            if let Some((x0, x1)) = diff_page_span(old, new) {
                let end = x1.min(usize::from(self.width));
                if x0 < end {
                    let span = &new[x0..end];
                    emit_mono_page_span(
                        &mut self.bus,
                        page as u8,
                        (x0 as u8).saturating_add(self.col_offset),
                        span,
                    )?;
                    sent += span.len();
                }
            }
        }
        Ok(sent)
    }

    #[inline]
    pub const fn y_align(&self) -> u32 {
        8
    }

    #[inline]
    pub fn as_sink<'d, 'p>(
        &'d mut self,
        page_buf: &'p mut [u8],
        luma_threshold: u8,
    ) -> PagedMonoSink<'d, 'p, Self> {
        PagedMonoSink::new(self, page_buf, luma_threshold)
    }

    #[inline]
    pub fn flush_rgb565_band(
        &mut self,
        rect: Rect,
        pixels: &[u16],
        page_buf: &mut [u8],
        luma_threshold: u8,
    ) -> Result<(), B::Error> {
        flush_rgb565_band_paged(
            &mut self.bus,
            self.width,
            self.height,
            self.col_offset,
            rect,
            pixels,
            page_buf,
            luma_threshold,
        )
    }
}

#[doc(hidden)]
pub trait PagedMonoDriver {
    type Error;

    fn y_align(&self) -> u32;
    fn flush_band(
        &mut self,
        rect: Rect,
        pixels: &[u16],
        page_buf: &mut [u8],
        luma_threshold: u8,
    ) -> Result<(), Self::Error>;
}

impl<B: DisplayCmdBus> PagedMonoDriver for Ssd1306<B> {
    type Error = B::Error;
    fn y_align(&self) -> u32 {
        Ssd1306::y_align(self)
    }
    fn flush_band(
        &mut self,
        rect: Rect,
        pixels: &[u16],
        page_buf: &mut [u8],
        luma_threshold: u8,
    ) -> Result<(), Self::Error> {
        self.flush_rgb565_band(rect, pixels, page_buf, luma_threshold)
    }
}

impl<B: DisplayCmdBus> PagedMonoDriver for Sh1106<B> {
    type Error = B::Error;
    fn y_align(&self) -> u32 {
        Sh1106::y_align(self)
    }
    fn flush_band(
        &mut self,
        rect: Rect,
        pixels: &[u16],
        page_buf: &mut [u8],
        luma_threshold: u8,
    ) -> Result<(), Self::Error> {
        self.flush_rgb565_band(rect, pixels, page_buf, luma_threshold)
    }
}

impl<B: DisplayCmdBus> PagedMonoDriver for St7565<B> {
    type Error = B::Error;
    fn y_align(&self) -> u32 {
        St7565::y_align(self)
    }
    fn flush_band(
        &mut self,
        rect: Rect,
        pixels: &[u16],
        page_buf: &mut [u8],
        luma_threshold: u8,
    ) -> Result<(), Self::Error> {
        self.flush_rgb565_band(rect, pixels, page_buf, luma_threshold)
    }
}

/// [`DisplaySink`](crate::DisplaySink) adapter for 8-row page-addressed monochrome controllers.
pub struct PagedMonoSink<'d, 'p, D> {
    driver: &'d mut D,
    page_buf: &'p mut [u8],
    luma_threshold: u8,
}

impl<'d, 'p, D> PagedMonoSink<'d, 'p, D> {
    #[inline]
    pub fn new(driver: &'d mut D, page_buf: &'p mut [u8], luma_threshold: u8) -> Self {
        Self {
            driver,
            page_buf,
            luma_threshold,
        }
    }
}

impl<D: PagedMonoDriver> crate::DisplaySink for PagedMonoSink<'_, '_, D> {
    type Error = D::Error;

    #[inline]
    fn y_align(&self) -> u32 {
        self.driver.y_align()
    }

    #[inline]
    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Self::Error> {
        self.driver
            .flush_band(rect, pixels, self.page_buf, self.luma_threshold)
    }
}

/// E-Paper refresh waveform policy.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum EpdRefreshMode {
    #[default]
    Full = 0,
    Partial = 1,
    Fast = 2,
}

/// Turnkey SSD1680 E-Paper controller driver supporting full and partial RAM updates.
pub struct Ssd1680<B> {
    bus: B,
    width: u16,
    height: u16,
    init_override: Option<&'static [InitCommand]>,
    extra_init: &'static [InitCommand],
}

impl<B> Ssd1680<B> {
    #[inline]
    pub const fn new(bus: B, width: u16, height: u16) -> Self {
        Self {
            bus,
            width,
            height,
            init_override: None,
            extra_init: &[],
        }
    }

    #[inline]
    pub const fn with_init_override(mut self, cmds: &'static [InitCommand]) -> Self {
        self.init_override = Some(cmds);
        self
    }

    #[inline]
    pub const fn with_extra_init(mut self, cmds: &'static [InitCommand]) -> Self {
        self.extra_init = cmds;
        self
    }

    #[inline]
    pub fn bus(&self) -> &B {
        &self.bus
    }

    #[inline]
    pub fn into_bus(self) -> B {
        self.bus
    }
}

impl<B: DisplayCmdBus> Ssd1680<B> {
    pub fn init(&mut self) -> Result<(), B::Error> {
        if let Some(cmds) = self.init_override {
            write_init_commands(&mut self.bus, cmds)?;
        } else {
            self.bus.write_command(0x12, &[])?; // SWRESET
            self.bus.delay_ms(10);
            let h_m1 = self.height.saturating_sub(1);
            self.bus
                .write_command(0x01, &[(h_m1 & 0xFF) as u8, (h_m1 >> 8) as u8, 0x00])?;
            self.bus.write_command(0x11, &[0x03])?; // X inc, Y inc
            self.bus.write_command(0x3C, &[0x05])?; // Border waveform
            self.bus.write_command(0x18, &[0x80])?; // Internal temp sensor
            self.set_ram_window(Rect::new(
                0,
                0,
                u32::from(self.width),
                u32::from(self.height),
            ))?;
        }
        write_init_commands(&mut self.bus, self.extra_init)
    }

    pub fn set_ram_window(&mut self, rect: Rect) -> Result<(), B::Error> {
        let vis = rect.intersect(Rect::new(
            0,
            0,
            u32::from(self.width),
            u32::from(self.height),
        ));
        if vis.is_empty() {
            return Ok(());
        }
        let x0 = vis.x as u16;
        let x_start_byte = x0 / 8;
        let x_end_byte = ((u32::from(x0) + vis.w).saturating_sub(1) / 8) as u16;
        let x_end_byte = x_end_byte.max(x_start_byte);
        let y0 = vis.y as u16;
        let y1 = y0.saturating_add(vis.h.saturating_sub(1).min(u32::from(u16::MAX)) as u16);
        self.bus
            .write_command(0x44, &[x_start_byte as u8, x_end_byte as u8])?;
        self.bus.write_command(
            0x45,
            &[
                (y0 & 0xFF) as u8,
                (y0 >> 8) as u8,
                (y1 & 0xFF) as u8,
                (y1 >> 8) as u8,
            ],
        )?;
        self.bus.write_command(0x4E, &[x_start_byte as u8])?;
        self.bus
            .write_command(0x4F, &[(y0 & 0xFF) as u8, (y0 >> 8) as u8])
    }

    /// Write packed `Mono1Msb` BW plane data into `rect` and trigger an EPD refresh sequence.
    pub fn flush_bw_rect(
        &mut self,
        rect: Rect,
        bw_bytes: &[u8],
        mode: EpdRefreshMode,
    ) -> Result<(), B::Error> {
        let vis = rect.intersect(Rect::new(
            0,
            0,
            u32::from(self.width),
            u32::from(self.height),
        ));
        if vis.is_empty() {
            return Ok(());
        }
        self.set_ram_window(vis)?;
        self.bus.write_command(0x24, &[])?;
        self.bus.write_pixels(bw_bytes)?;
        let seq = match mode {
            EpdRefreshMode::Full => 0xF7,
            EpdRefreshMode::Partial => 0xFF,
            EpdRefreshMode::Fast => 0xC7,
        };
        self.bus.write_command(0x22, &[seq])?;
        self.bus.write_command(0x20, &[])
    }
}
