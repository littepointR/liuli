use crate::view::{PageOrder, walk_page};
#[cfg(all(feature = "output-routing", liuli_output_behavior))]
mod behavior;
#[cfg(all(feature = "output-routing", liuli_output_animation_tail))]
#[doc(hidden)]
pub use behavior::AnimationTail;
#[cfg(all(feature = "output-routing", liuli_output_behavior))]
#[doc(hidden)]
pub use behavior::BehaviorEdits;
#[cfg(all(feature = "output-routing", liuli_output_widget))]
pub use behavior::ModelPainter;
#[cfg(feature = "output-routing")]
mod palette;
mod selection;
use crate::capacity::{BuildError, MAX_COMMANDS, MAX_DEPTH, MAX_NODES};
use crate::fill::PartFill;
use crate::geometry::{Point, Rect, Rgb565, Size};
use crate::node::{RetainedNode, RetainedTree};
use crate::part_style::{IconPosition, ResolvedParts, VisualState, WidgetPart};
use crate::time::{ANIM_SCALE, AnimPool, AnimProp};
use crate::view::{
    EllipsisMode, FontId, IconKind, Key, NodeKind, NumericRange, PaintMode, SlotLink, StoredProps,
    SubpixelOrder, TextAlign, TextGamma, TextStyleFlags, WrapMode,
};
#[cfg(feature = "output-routing")]
#[doc(hidden)]
pub use palette::PalettePatch;
use selection::{
    paint_selection, paint_sliding_indicator, paint_sliding_invert_indicator, paint_tab,
    selection_progress,
};

#[repr(transparent)]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub struct TextId(pub u16);

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum PaintCmd {
    Empty = 0,
    /// UTF-8 run owned by this command list and shaped as a single paragraph.
    TextRun {
        pos: Point,
        clip: Rect,
        color: Rgb565,
        wrap_width: u16,
        font: FontId,
        packed_style: u8,
        start: u16,
        len: u16,
    } = 36,
    Bitmap {
        angle: u8,
        alpha: u8,
        fit: crate::bitmap::ImageFit,
        rect: Rect,
        clip: Rect,
        source: &'static crate::bitmap::Bitmap,
    } = 8,
    Surface {
        rect: Rect,
        clip: Rect,
        index: u16,
        angle: u8,
        alpha: u8,
        fit: crate::bitmap::ImageFit,
    } = 9,
    Shadow {
        rect: Rect,
        clip: Rect,
        shadow: crate::effects::Shadow,
        projection: crate::effects::Projection,
        radius: u8,
    } = 10,
    Group {
        rect: Rect,
        clip: Rect,
        index: u8,
        end: u16,
    } = 11,
    FillRect {
        rect: Rect,
        clip: Rect,
        color: Rgb565,
    } = 1,
    StrokeRect {
        rect: Rect,
        clip: Rect,
        color: Rgb565,
        width: u8,
    } = 2,
    StrokeRoundedRect {
        rect: Rect,
        clip: Rect,
        color: Rgb565,
        width: u8,
        radius: u8,
    } = 12,
    FillRoundedRect {
        rect: Rect,
        clip: Rect,
        color: Rgb565,
        radius: u8,
        border_color: Option<Rgb565>,
        border_width: u8,
    } = 3,
    Text {
        pos: Point,
        clip: Rect,
        wrap_width: u32,
        text: TextId,
        color: Rgb565,
        font: FontId,
        align: TextAlign,
        max_lines: u8,
        ellipsis: EllipsisMode,
        style: TextStyleFlags,
        letter_spacing: i8,
        line_spacing: i8,
    } = 4,
    RoundedOverlay {
        rect: Rect,
        clip: Rect,
        color: Rgb565,
        alpha: u8,
        radius: u8,
    } = 30,
    Overlay {
        rect: Rect,
        clip: Rect,
        color: Rgb565,
        alpha: u8,
    } = 5,
    Icon {
        rect: Rect,
        clip: Rect,
        kind: IconKind,
        color: Rgb565,
    } = 6,
    Sparkline {
        rect: Rect,
        clip: Rect,
        color: Rgb565,
        series: u8,
        min: i16,
        max: i16,
        stroke_width: u8,
    } = 7,
    Line {
        p0: Point,
        p1: Point,
        clip: Rect,
        color: Rgb565,
        width: u8,
        aa: bool,
        alpha: u8,
    } = 13,
    Circle {
        center: Point,
        clip: Rect,
        radius: u16,
        fill: Option<Rgb565>,
        border_color: Option<Rgb565>,
        border_width: u8,
        alpha: u8,
    } = 14,
    Arc {
        center: Point,
        clip: Rect,
        radius: u16,
        start_deg: i16,
        sweep_deg: i16,
        color: Rgb565,
        width: u8,
        cap_round: bool,
        /// Zero fills the arc; a positive width paints its inner outline only.
        edge_width: u8,
        alpha: u8,
    } = 15,
    InlineText {
        pos: Point,
        clip: Rect,
        color: Rgb565,
        wrap_width: u16,
        font: FontId,
        packed_style: u8,
        len: u8,
        bytes: [u8; 12],
    } = 16,
    GradientRect {
        rect: Rect,
        clip: Rect,
        start: Rgb565,
        end: Rgb565,
        direction: u8,
        radius: u8,
    } = 17,
    /// The indicator may occupy only a prefix of the whole track (`span`).
    #[cfg(feature = "surfaces")]
    RampRect {
        rtl: bool,
        radius: u16,
        span: u32,
        rect: Rect,
        clip: Rect,
        gradient: &'static crate::fill::Gradient,
    } = 37,
    #[cfg(feature = "surfaces")]
    RampArc {
        width: u8,
        radius: u16,
        sweep: i16,
        angles: crate::composition::DialAngles,
        center: Point,
        clip: Rect,
        gradient: &'static crate::fill::Gradient,
    } = 38,
    #[cfg(feature = "surfaces")]
    RampCorners {
        smooth: bool,
        radii: [u8; 4],
        rect: Rect,
        clip: Rect,
        gradient: &'static crate::fill::Gradient,
    } = 39,
    #[cfg(feature = "surfaces")]
    RampPath {
        rule: crate::path::FillRule,
        rect: Rect,
        clip: crate::geometry::CompactRect,
        path: &'static crate::path::Path<'static>,
        gradient: &'static crate::fill::Gradient,
    } = 40,
    /// Vertical gradient below a linear upper edge, with the rightmost X excluded.
    #[cfg(feature = "surfaces")]
    GradientArea {
        phase_x: u8,
        start: Rgb565,
        end: Rgb565,
        left_y: i32,
        right_y: i32,
        rect: Rect,
        clip: Rect,
    } = 35,
    StaticPath {
        alpha: u8,
        color: Rgb565,
        paint: crate::path::PathPaint,
        path: &'static crate::path::Path<'static>,
        rect: Rect,
        clip: Rect,
    } = 19,
    PathRun {
        paint: crate::path::PathPaint,
        color: Rgb565,
        chunks: u16,
        alpha: u8,
        rect: Rect,
        clip: Rect,
    } = 20,
    PathEdges {
        len: u8,
        edges: [crate::path::PathEdge; 4],
    } = 21,
    MaskGroup {
        radius: u8,
        slot: u16,
        end: u16,
        rect: Rect,
        clip: Rect,
        composition: &'static crate::composition::SurfaceComposition,
    } = 22,
    OutlineShadow {
        rule: crate::path::FillRule,
        shadow: crate::effects::Shadow,
        path: &'static crate::path::Path<'static>,
        rect: Rect,
        clip: Rect,
    } = 23,
    PathRing {
        rule: crate::path::FillRule,
        outer: i8,
        inner: i8,
        color: Rgb565,
        path: &'static crate::path::Path<'static>,
        rect: Rect,
        clip: Rect,
    } = 24,
    WideRound {
        rect: Rect,
        clip: Rect,
        radius: u32,
        color: Rgb565,
        width: u8,
        alpha: u8,
    } = 25,
    WideRoundShadow {
        rect: Rect,
        clip: Rect,
        shadow: crate::effects::Shadow,
        radius: u32,
    } = 26,
    #[cfg(feature = "surfaces")]
    SmoothRoundedRect {
        border_width: u8,
        smooth: bool,
        alpha: u8,
        fill: Option<Rgb565>,
        border_color: Option<Rgb565>,
        radii: [u8; 4],
        rect: Rect,
        clip: Rect,
    } = 27,
    #[cfg(feature = "surfaces")]
    RevealGroup {
        radius_px: u16,
        end: u16,
        center: Point,
        rect: Rect,
        clip: Rect,
    } = 28,
    AlphaMask {
        color: Rgb565,
        alpha: u8,
        rect: Rect,
        clip: Rect,
        source: &'static crate::bitmap::Bitmap,
    } = 18,
    SubText {
        font: FontId,
        align: TextAlign,
        ellipsis: EllipsisMode,
        text: TextId,
        start: u16,
        len: u16,
        color: Rgb565,
        wrap_width: u16,
        style: TextStyleFlags,
        letter_spacing: i8,
        pos: Point,
        clip: Rect,
    } = 29,
    #[cfg(feature = "surfaces")]
    RadialGradient {
        inner_alpha: u8,
        outer_alpha: u8,
        ring_width: u8,
        shape_flags: u8,
        radii: [u8; 4],
        center_dx: i16,
        center_dy: i16,
        radius_px: u16,
        inner_color: Rgb565,
        outer_color: Rgb565,
        clip: crate::geometry::CompactRect,
        rect: Rect,
    } = 31,
    #[cfg(feature = "surfaces")]
    GradientBorder {
        direction: u8,
        border_width: u8,
        alpha_flags: u8,
        radii: [u8; 4],
        start: Rgb565,
        end: Rgb565,
        rect: Rect,
        clip: Rect,
    } = 32,
    #[cfg(feature = "surfaces")]
    PathRadial {
        alphas: u8,
        ring_flags: u8,
        rule: crate::path::FillRule,
        center_dx: i16,
        center_dy: i16,
        radius_px: u16,
        inner_color: Rgb565,
        outer_color: Rgb565,
        clip: crate::geometry::CompactRect,
        path: &'static crate::path::Path<'static>,
        rect: Rect,
    } = 34,
    BitMatrix {
        x: i16,
        y: i16,
        clip: crate::geometry::CompactRect,
        fg: Rgb565,
        scale: u8,
        cols: u8,
        rows: u8,
        bits: [u8; 21],
    } = 33,
}

impl PaintCmd {
    #[cfg(feature = "page-transitions")]
    #[inline]
    pub fn intersect_clip(mut self, extra: Rect) -> Self {
        match &mut self {
            PaintCmd::Empty | PaintCmd::PathEdges { .. } => {}
            PaintCmd::TextRun { clip, .. }
            | PaintCmd::Bitmap { clip, .. }
            | PaintCmd::Surface { clip, .. }
            | PaintCmd::Shadow { clip, .. }
            | PaintCmd::Group { clip, .. }
            | PaintCmd::FillRect { clip, .. }
            | PaintCmd::StrokeRect { clip, .. }
            | PaintCmd::StrokeRoundedRect { clip, .. }
            | PaintCmd::FillRoundedRect { clip, .. }
            | PaintCmd::Text { clip, .. }
            | PaintCmd::RoundedOverlay { clip, .. }
            | PaintCmd::Overlay { clip, .. }
            | PaintCmd::Icon { clip, .. }
            | PaintCmd::Sparkline { clip, .. }
            | PaintCmd::Line { clip, .. }
            | PaintCmd::Circle { clip, .. }
            | PaintCmd::Arc { clip, .. }
            | PaintCmd::InlineText { clip, .. }
            | PaintCmd::GradientRect { clip, .. }
            | PaintCmd::StaticPath { clip, .. }
            | PaintCmd::PathRun { clip, .. }
            | PaintCmd::MaskGroup { clip, .. }
            | PaintCmd::OutlineShadow { clip, .. }
            | PaintCmd::PathRing { clip, .. }
            | PaintCmd::WideRound { clip, .. }
            | PaintCmd::WideRoundShadow { clip, .. }
            | PaintCmd::AlphaMask { clip, .. }
            | PaintCmd::SubText { clip, .. } => {
                *clip = clip.intersect(extra);
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::RampRect { clip, .. }
            | PaintCmd::RampArc { clip, .. }
            | PaintCmd::RampCorners { clip, .. }
            | PaintCmd::GradientArea { clip, .. }
            | PaintCmd::SmoothRoundedRect { clip, .. }
            | PaintCmd::RevealGroup { clip, .. }
            | PaintCmd::GradientBorder { clip, .. } => {
                *clip = clip.intersect(extra);
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::RampPath { clip, .. }
            | PaintCmd::RadialGradient { clip, .. }
            | PaintCmd::PathRadial { clip, .. } => {
                *clip = crate::geometry::CompactRect::from_rect(clip.to_rect().intersect(extra));
            }
            PaintCmd::BitMatrix { clip, .. } => {
                *clip = crate::geometry::CompactRect::from_rect(clip.to_rect().intersect(extra));
            }
        }
        self
    }
}

/// Safely slice a UTF-8 string by approximate byte offset and length on valid char boundaries.
#[inline]
pub fn slice_utf8_safe(s: &str, start: u16, len: u16) -> &str {
    let bytes = s.as_bytes();
    let mut b0 = usize::from(start).min(bytes.len());
    while b0 < bytes.len() && !s.is_char_boundary(b0) {
        b0 += 1;
    }
    let mut b1 = b0.saturating_add(usize::from(len)).min(bytes.len());
    while b1 > b0 && !s.is_char_boundary(b1) {
        b1 -= 1;
    }
    &s[b0..b1]
}

pub const GRADIENT_HORIZONTAL: u8 = 0;
pub const GRADIENT_VERTICAL: u8 = 1;
pub const GRADIENT_DIAGONAL: u8 = 2;

/// Sentinel alpha for `PaintCmd::Overlay` and `PaintCmd::RoundedOverlay` that performs
/// bitwise 1-bit/RGB565 pixel inversion (`*px ^= 0xFFFF`).
pub const INVERT_ALPHA: u8 = 0xFF;

fn arc_bounds(center: Point, radius: u16, width: u8) -> Rect {
    let r = i32::from(radius) + i32::from(width) + 2;
    let size = (r * 2 + 1) as u32;
    Rect::new(
        center.x.saturating_sub(r),
        center.y.saturating_sub(r),
        size,
        size,
    )
}

const _: () = assert!(core::mem::size_of::<PaintCmd>() <= 48);

impl PaintCmd {
    pub const EMPTY: Self = Self::Empty;

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub const fn text(
        pos: Point,
        clip: Rect,
        text: TextId,
        color: Rgb565,
        wrap_width: u32,
        max_lines: u8,
        ellipsis: bool,
        font: FontId,
        align: TextAlign,
    ) -> Self {
        Self::text_full(
            pos,
            clip,
            text,
            color,
            wrap_width,
            max_lines,
            EllipsisMode::from_bool(ellipsis),
            font,
            align,
            TextStyleFlags::DEFAULT,
            0,
            0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub const fn text_styled(
        pos: Point,
        clip: Rect,
        text: TextId,
        color: Rgb565,
        wrap_width: u32,
        max_lines: u8,
        ellipsis: bool,
        font: FontId,
        align: TextAlign,
        style: TextStyleFlags,
        letter_spacing: i8,
        line_spacing: i8,
    ) -> Self {
        Self::text_full(
            pos,
            clip,
            text,
            color,
            wrap_width,
            max_lines,
            EllipsisMode::from_bool(ellipsis),
            font,
            align,
            style,
            letter_spacing,
            line_spacing,
        )
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub const fn text_full(
        pos: Point,
        clip: Rect,
        text: TextId,
        color: Rgb565,
        wrap_width: u32,
        max_lines: u8,
        ellipsis: EllipsisMode,
        font: FontId,
        align: TextAlign,
        style: TextStyleFlags,
        letter_spacing: i8,
        line_spacing: i8,
    ) -> Self {
        Self::Text {
            pos,
            clip,
            wrap_width,
            text,
            color,
            font,
            align,
            max_lines,
            ellipsis,
            style,
            letter_spacing,
            line_spacing,
        }
    }

    #[inline]
    pub const fn pack_inline_style(
        align: TextAlign,
        ellipsis: EllipsisMode,
        gamma: TextGamma,
        subpixel: SubpixelOrder,
    ) -> u8 {
        ((align as u8) & 0b11)
            | (((ellipsis as u8) & 0b11) << 2)
            | (((gamma as u8) & 0b1) << 4)
            | (((subpixel as u8) & 0b11) << 5)
    }

    #[inline]
    pub const fn unpack_inline_style(packed: u8) -> (TextAlign, EllipsisMode, TextStyleFlags) {
        let align = match packed & 0b11 {
            1 => TextAlign::Center,
            2 => TextAlign::End,
            _ => TextAlign::Start,
        };
        let ellipsis = EllipsisMode::from_raw((packed >> 2) & 0b11);
        let gamma = if (packed & (1 << 4)) != 0 {
            TextGamma::Perceptual
        } else {
            TextGamma::Linear
        };
        let subpixel = match (packed >> 5) & 0b11 {
            1 => SubpixelOrder::Rgb,
            2 => SubpixelOrder::Bgr,
            _ => SubpixelOrder::None,
        };
        let style = TextStyleFlags::DEFAULT
            .with_gamma(gamma)
            .with_subpixel(subpixel)
            .with_resolved_align(packed & 0x80 != 0);
        (align, ellipsis, style)
    }

    fn with_resolved_inline_align(mut self, resolved: bool) -> Self {
        if let Self::InlineText { packed_style, .. } = &mut self {
            *packed_style = (*packed_style & 0x7f) | ((resolved as u8) << 7);
        }
        self
    }

    #[inline]
    pub fn inline_text(
        pos: Point,
        clip: Rect,
        text: &str,
        color: Rgb565,
        wrap_width: u16,
        font: FontId,
        align: TextAlign,
    ) -> Option<Self> {
        Self::inline_text_ellipsis(
            pos,
            clip,
            text,
            color,
            wrap_width,
            font,
            align,
            EllipsisMode::None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn inline_text_ellipsis(
        pos: Point,
        clip: Rect,
        text: &str,
        color: Rgb565,
        wrap_width: u16,
        font: FontId,
        align: TextAlign,
        ellipsis: EllipsisMode,
    ) -> Option<Self> {
        let mut take = 0usize;
        for (idx, ch) in text.char_indices() {
            let end = idx + ch.len_utf8();
            if end <= 12 {
                take = end;
            } else {
                break;
            }
        }
        if take == 0 {
            return None;
        }
        let mut bytes = [0u8; 12];
        bytes[..take].copy_from_slice(&text.as_bytes()[..take]);
        Some(Self::InlineText {
            pos,
            clip,
            color,
            wrap_width,
            font,
            packed_style: Self::pack_inline_style(
                align,
                ellipsis,
                TextGamma::Linear,
                SubpixelOrder::None,
            ),
            len: take as u8,
            bytes,
        })
    }

    /// Express geometry relative to an origin, optionally restricting the global clip first.
    pub fn relative_to(mut self, origin: Point, region: Option<Rect>) -> Self {
        if origin.x == 0 && origin.y == 0 && region.is_none() {
            return self;
        }
        let dx = origin.x.saturating_neg();
        let dy = origin.y.saturating_neg();
        let point = |p: &mut Point| {
            p.x = p.x.saturating_add(dx);
            p.y = p.y.saturating_add(dy);
        };
        let clip = match &mut self {
            PaintCmd::Empty | PaintCmd::PathEdges { .. } => return self,
            PaintCmd::BitMatrix { x, y, clip, .. } => {
                *x = x.saturating_add(dx.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16);
                *y = y.saturating_add(dy.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16);
                let expanded = clip.to_rect();
                let clipped = region
                    .map_or(expanded, |r| expanded.intersect(r))
                    .translate(dx, dy);
                *clip = crate::geometry::CompactRect::from_rect(clipped);
                return self;
            }
            PaintCmd::Text { pos, clip, .. }
            | PaintCmd::TextRun { pos, clip, .. }
            | PaintCmd::InlineText { pos, clip, .. }
            | PaintCmd::SubText { pos, clip, .. } => {
                point(pos);
                clip
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::RampArc { center, clip, .. } => {
                point(center);
                clip
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::RampRect { rect, clip, .. } => {
                *rect = rect.translate(dx, dy);
                clip
            }
            PaintCmd::Circle { center, clip, .. } | PaintCmd::Arc { center, clip, .. } => {
                point(center);
                clip
            }
            PaintCmd::Line { p0, p1, clip, .. } => {
                point(p0);
                point(p1);
                clip
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::RevealGroup {
                center, rect, clip, ..
            } => {
                point(center);
                *rect = rect.translate(dx, dy);
                clip
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::GradientArea {
                rect,
                clip,
                left_y,
                right_y,
                ..
            } => {
                *rect = rect.translate(dx, dy);
                *left_y = left_y.saturating_add(dy);
                *right_y = right_y.saturating_add(dy);
                clip
            }
            PaintCmd::Bitmap { rect, clip, .. }
            | PaintCmd::Surface { rect, clip, .. }
            | PaintCmd::Group { rect, clip, .. }
            | PaintCmd::Shadow { rect, clip, .. }
            | PaintCmd::FillRect { rect, clip, .. }
            | PaintCmd::StrokeRect { rect, clip, .. }
            | PaintCmd::FillRoundedRect { rect, clip, .. }
            | PaintCmd::StrokeRoundedRect { rect, clip, .. }
            | PaintCmd::RoundedOverlay { rect, clip, .. }
            | PaintCmd::Overlay { rect, clip, .. }
            | PaintCmd::Icon { rect, clip, .. }
            | PaintCmd::Sparkline { rect, clip, .. }
            | PaintCmd::GradientRect { rect, clip, .. }
            | PaintCmd::AlphaMask { rect, clip, .. }
            | PaintCmd::MaskGroup { rect, clip, .. }
            | PaintCmd::WideRoundShadow { rect, clip, .. }
            | PaintCmd::OutlineShadow { rect, clip, .. }
            | PaintCmd::StaticPath { rect, clip, .. }
            | PaintCmd::PathRing { rect, clip, .. }
            | PaintCmd::WideRound { rect, clip, .. }
            | PaintCmd::PathRun { rect, clip, .. } => {
                *rect = rect.translate(dx, dy);
                clip
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::RadialGradient { rect, clip, .. }
            | PaintCmd::RampPath { rect, clip, .. }
            | PaintCmd::PathRadial { rect, clip, .. } => {
                *rect = rect.translate(dx, dy);
                let expanded = clip.to_rect();
                let clipped = region
                    .map_or(expanded, |r| expanded.intersect(r))
                    .translate(dx, dy);
                *clip = crate::geometry::CompactRect::from_rect(clipped);
                return self;
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::SmoothRoundedRect { rect, clip, .. }
            | PaintCmd::RampCorners { rect, clip, .. }
            | PaintCmd::GradientBorder { rect, clip, .. } => {
                *rect = rect.translate(dx, dy);
                clip
            }
        };
        *clip = region
            .map_or(*clip, |r| clip.intersect(r))
            .translate(dx, dy);
        self
    }
    pub fn bounds(&self) -> Rect {
        match *self {
            #[cfg(feature = "surfaces")]
            Self::GradientArea {
                rect,
                clip,
                left_y,
                right_y,
                ..
            } => {
                let y = rect.y.max(left_y.min(right_y));
                let h = (rect.bottom64() - i64::from(y)).max(0) as u32;
                Rect::new(rect.x, y, rect.w, h).intersect(clip)
            }
            Self::Empty | Self::PathEdges { .. } => Rect::ZERO,
            Self::WideRoundShadow {
                rect, clip, shadow, ..
            }
            | Self::OutlineShadow {
                rect, clip, shadow, ..
            } => shadow.bounds(rect).intersect(clip),
            Self::Shadow {
                rect, clip, shadow, ..
            } => shadow.bounds(rect).intersect(clip),
            Self::PathRing {
                rect, clip, outer, ..
            } => rect.expand(outer.max(0) as u32).intersect(clip),
            Self::WideRound { rect, clip, .. }
            | Self::Group { rect, clip, .. }
            | Self::StaticPath { rect, clip, .. }
            | Self::PathRun { rect, clip, .. }
            | Self::MaskGroup { rect, clip, .. }
            | Self::Surface { rect, clip, .. }
            | Self::Bitmap { rect, clip, .. }
            | Self::FillRect { rect, clip, .. }
            | Self::StrokeRect { rect, clip, .. }
            | Self::StrokeRoundedRect { rect, clip, .. }
            | Self::FillRoundedRect { rect, clip, .. }
            | Self::RoundedOverlay { rect, clip, .. }
            | Self::Overlay { rect, clip, .. }
            | Self::Icon { rect, clip, .. }
            | Self::Sparkline { rect, clip, .. }
            | Self::GradientRect { rect, clip, .. }
            | Self::AlphaMask { rect, clip, .. } => rect.intersect(clip),
            #[cfg(feature = "surfaces")]
            Self::SmoothRoundedRect { rect, clip, .. }
            | Self::RampCorners { rect, clip, .. }
            | Self::RampRect { rect, clip, .. }
            | Self::RevealGroup { rect, clip, .. }
            | Self::GradientBorder { rect, clip, .. } => rect.intersect(clip),
            #[cfg(feature = "surfaces")]
            Self::RadialGradient { rect, clip, .. }
            | Self::RampPath { rect, clip, .. }
            | Self::PathRadial { rect, clip, .. } => rect.intersect(clip.to_rect()),
            Self::BitMatrix {
                x,
                y,
                clip,
                scale,
                cols,
                rows,
                ..
            } => Rect::new(
                i32::from(x),
                i32::from(y),
                u32::from(cols).saturating_mul(u32::from(scale)),
                u32::from(rows).saturating_mul(u32::from(scale)),
            )
            .intersect(clip.to_rect()),
            Self::Text { clip, .. }
            | Self::TextRun { clip, .. }
            | Self::InlineText { clip, .. }
            | Self::SubText { clip, .. } => clip,
            Self::Line {
                p0,
                p1,
                clip,
                width,
                ..
            } => {
                let pad = i32::from(width.max(1)) / 2 + 2;
                let x0 = p0.x.min(p1.x).saturating_sub(pad);
                let y0 = p0.y.min(p1.y).saturating_sub(pad);
                let x1 = p0.x.max(p1.x).saturating_add(pad + 1);
                let y1 = p0.y.max(p1.y).saturating_add(pad + 1);
                Rect::new(
                    x0,
                    y0,
                    x1.saturating_sub(x0).max(0) as u32,
                    y1.saturating_sub(y0).max(0) as u32,
                )
                .intersect(clip)
            }
            Self::Circle {
                center,
                clip,
                radius,
                border_width,
                ..
            } => {
                let r = i32::from(radius) + i32::from(border_width) + 2;
                let size = (r * 2 + 1).max(0) as u32;
                Rect::new(
                    center.x.saturating_sub(r),
                    center.y.saturating_sub(r),
                    size,
                    size,
                )
                .intersect(clip)
            }
            Self::Arc {
                center,
                clip,
                radius,
                width,
                ..
            } => arc_bounds(center, radius, width).intersect(clip),
            #[cfg(feature = "surfaces")]
            Self::RampArc {
                center,
                radius,
                width,
                clip,
                ..
            } => arc_bounds(center, radius, width).intersect(clip),
        }
    }
}

/// Explicit zero discriminant keeps empty owned resources in .bss on MCU targets.
#[cfg(any(feature = "owned-images", feature = "shaped-inline"))]
#[repr(u8)]
pub enum ResourceList<T> {
    Empty,
    Items(alloc::vec::Vec<T>),
}
#[cfg(any(feature = "owned-images", feature = "shaped-inline"))]
impl<T> ResourceList<T> {
    pub fn as_ref(&self) -> Option<&alloc::vec::Vec<T>> {
        match self {
            Self::Empty => None,
            Self::Items(v) => Some(v),
        }
    }
    pub fn as_mut(&mut self) -> Option<&mut alloc::vec::Vec<T>> {
        match self {
            Self::Empty => None,
            Self::Items(v) => Some(v),
        }
    }
    pub(crate) fn items(&mut self) -> &mut alloc::vec::Vec<T> {
        if matches!(self, Self::Empty) {
            *self = Self::Items(alloc::vec::Vec::new());
        }
        match self {
            Self::Items(v) => v,
            Self::Empty => unreachable!(),
        }
    }
}
// Text updates retain their command and only replace bytes in the text pool.
const CONTROL_SPANS: usize = if cfg!(any(
    liuli_output_slider,
    liuli_output_control,
    liuli_output_behavior,
    liuli_output_palette
)) {
    crate::scene::LOCAL_PROPERTIES
} else {
    0
};

pub struct CommandList {
    #[cfg(feature = "shaped-inline")]
    text_runs: ResourceList<u8>,
    #[cfg(feature = "raster-profile")]
    pub profile: crate::profile::RasterProfile,
    has_masks: [bool; (crate::capacity::MASKS && crate::capacity::MAX_EFFECTS > 0) as usize],
    pub effect_error_key: Option<crate::view::Key>,
    #[cfg(feature = "layers")]
    pub layers: ResourceList<crate::layers::LayerCache>,
    #[cfg(feature = "layers")]
    pub layer_budget: Option<usize>,
    #[cfg(feature = "layer-pool")]
    pub(crate) layer_memory: Option<crate::layer_memory::Binding>,
    #[cfg(feature = "layers")]
    pub(crate) used_layers: u8,

    #[cfg(feature = "owned-images")]
    surfaces: ResourceList<alloc::sync::Arc<crate::bitmap::OwnedBitmap>>,
    control_spans: [(u16, u16); CONTROL_SPANS],
    control_count: [u8; (CONTROL_SPANS != 0) as usize],
    pub cmds: [PaintCmd; MAX_COMMANDS],
    pub cmd_y_mask: [u32; MAX_COMMANDS],
    pub count: usize,
    pub root_bg: Rgb565,
    pub screen: Rect,
    #[cfg(feature = "page-transitions")]
    pub stage_rect: Rect,
    #[cfg(feature = "page-transitions")]
    pub stage_range: (u16, u16),
}

/// Maps `[y0, y1_excl)` into a conservative 32-bit coarse Y-strip mask (16 px per bit).
#[inline]
pub const fn y_range_strip_mask(y0: i32, y1_excl: i32) -> u32 {
    if y0 >= y1_excl {
        return 0;
    }
    let mut b0 = y0 >> 4;
    if b0 < 0 {
        b0 = 0;
    } else if b0 > 31 {
        b0 = 31;
    }
    let mut b1 = y1_excl.saturating_sub(1) >> 4;
    if b1 < 0 {
        b1 = 0;
    } else if b1 > 31 {
        b1 = 31;
    }
    let b0 = b0 as u32;
    let b1 = b1 as u32;
    (u32::MAX << b0) & (u32::MAX >> (31 - b1))
}

#[inline]
fn cmd_strip_mask(cmd: &PaintCmd) -> u32 {
    match *cmd {
        #[cfg(feature = "layers")]
        PaintCmd::Group { .. } => u32::MAX,
        PaintCmd::MaskGroup { .. } | PaintCmd::PathRun { .. } => u32::MAX,
        #[cfg(feature = "surfaces")]
        PaintCmd::RevealGroup { .. } => u32::MAX,
        _ => {
            let b = cmd.bounds();
            if b.w == 0 || b.h == 0 {
                0
            } else {
                y_range_strip_mask(b.y, b.y.saturating_add_unsigned(b.h))
            }
        }
    }
}

impl CommandList {
    /// Text emitted by a custom canvas command, borrowed for this frame.
    pub fn canvas_text<'a>(&'a self, cmd: &'a PaintCmd) -> Option<&'a str> {
        match cmd {
            PaintCmd::InlineText { bytes, len, .. } => {
                core::str::from_utf8(bytes.get(..usize::from(*len))?).ok()
            }
            PaintCmd::TextRun { start, len, .. } => Some(self.text_run(*start, *len)),
            _ => None,
        }
    }

    /// Borrow a logical run referenced by `PaintCmd::TextRun` for this frame.
    pub fn text_run(&self, _start: u16, _len: u16) -> &str {
        #[cfg(feature = "shaped-inline")]
        if let Some(bytes) = self
            .text_runs
            .as_ref()
            .and_then(|all| all.get(usize::from(_start)..usize::from(_start) + usize::from(_len)))
        {
            return core::str::from_utf8(bytes).unwrap_or("");
        }
        ""
    }
    pub const ZERO: Self = Self {
        #[cfg(feature = "shaped-inline")]
        text_runs: ResourceList::Empty,
        #[cfg(feature = "raster-profile")]
        profile: crate::profile::RasterProfile::new(),
        has_masks: [false; (crate::capacity::MASKS && crate::capacity::MAX_EFFECTS > 0) as usize],
        effect_error_key: None,
        #[cfg(feature = "owned-images")]
        surfaces: ResourceList::Empty,
        #[cfg(feature = "layers")]
        layers: ResourceList::Empty,
        #[cfg(feature = "layers")]
        layer_budget: None,
        #[cfg(feature = "layer-pool")]
        layer_memory: None,
        #[cfg(feature = "layers")]
        used_layers: 0,
        control_spans: [(0, 0); CONTROL_SPANS],
        control_count: [0; (CONTROL_SPANS != 0) as usize],
        cmds: [PaintCmd::EMPTY; MAX_COMMANDS],
        cmd_y_mask: [0; MAX_COMMANDS],
        count: 0,
        root_bg: Rgb565::new(0, 0, 0),
        screen: Rect::ZERO,
        #[cfg(feature = "page-transitions")]
        stage_rect: Rect::ZERO,
        #[cfg(feature = "page-transitions")]
        stage_range: (0, 0),
    };

    pub const fn new() -> Self {
        Self::ZERO
    }

    /// Configures an explicit layer RAM budget (in bytes) on this command list.
    #[cfg(feature = "layers")]
    #[inline]
    pub const fn with_layer_budget(mut self, bytes: usize) -> Self {
        self.layer_budget = Some(bytes);
        self
    }

    pub fn has_mask_groups(&self) -> bool {
        self.has_masks.first().copied().unwrap_or(false)
    }
    pub fn reset(&mut self) {
        let count = self.tracked_control_count();
        for (_, first) in &mut self.control_spans[..count] {
            if *first != ANIMATION_PENDING {
                *first = u16::MAX;
            }
        }
        #[cfg(feature = "shaped-inline")]
        if let Some(text) = self.text_runs.as_mut() {
            text.clear();
        }
        self.has_masks.fill(false);
        self.count = 0;
        self.effect_error_key = None;
        #[cfg(feature = "page-transitions")]
        {
            self.stage_rect = Rect::ZERO;
            self.stage_range = (0, 0);
        }
        #[cfg(feature = "layers")]
        {
            self.used_layers = 0;
        }
        #[cfg(feature = "owned-images")]
        if let Some(v) = self.surfaces.as_mut() {
            v.clear();
        }
    }

    pub fn image(&self, cmd: PaintCmd) -> Option<crate::bitmap::BitmapView<'_>> {
        match cmd {
            PaintCmd::Bitmap { source, .. } => Some(*source),
            #[cfg(feature = "owned-images")]
            PaintCmd::Surface { index, .. } => {
                Some(self.surfaces.as_ref()?.get(usize::from(index))?.view())
            }
            _ => None,
        }
    }
    /// Counts in CacheReuse order, restricted to layers emitted by this command list.
    #[cfg(feature = "raster-profile")]
    pub fn cache_reuse_counts(&self) -> [u32; 7] {
        #[allow(unused_mut)]
        let mut counts = [0; 7];
        #[cfg(feature = "layers")]
        if let Some(layers) = self.layers.as_ref() {
            for l in &layers[..usize::from(self.used_layers)] {
                counts[l.reuse as usize] += 1;
            }
        }
        counts
    }
    /// Number of isolated subtrees that reused an earlier frame's pixel cache.
    pub fn reused_groups(&self) -> usize {
        #[cfg(feature = "layers")]
        {
            self.layers
                .as_ref()
                .into_iter()
                .flatten()
                .take(usize::from(self.used_layers))
                .filter(|l| l.group.borrow().reused)
                .count()
        }
        #[cfg(not(feature = "layers"))]
        {
            0
        }
    }
    pub fn cached_layer_bytes(&self) -> usize {
        #[cfg(feature = "layers")]
        {
            self.layer_bytes()
        }
        #[cfg(not(feature = "layers"))]
        {
            0
        }
    }
    /// Area of source pixels retained from the previous frame, including partial layers.
    pub fn retained_layer_pixels(&self) -> u64 {
        #[cfg(feature = "layers")]
        {
            self.layers
                .as_ref()
                .into_iter()
                .flatten()
                .take(usize::from(self.used_layers))
                .map(|l| l.retained.area64())
                .sum()
        }
        #[cfg(not(feature = "layers"))]
        {
            0
        }
    }
    pub fn group_style(&self, index: u8) -> Option<(crate::effects::Layer, u8)> {
        #[cfg(feature = "layers")]
        {
            let l = self.layers.as_ref()?.get(usize::from(index))?;
            Some((l.style, l.radius))
        }
        #[cfg(not(feature = "layers"))]
        {
            let _ = index;
            None
        }
    }
    pub fn group_composition(
        &self,
        index: u8,
    ) -> Option<(
        Rect,
        Option<crate::composition::SurfaceComposition>,
        Option<crate::effects::Shadow>,
    )> {
        #[cfg(feature = "layers")]
        {
            let cache = self.layers.as_ref()?.get(usize::from(index))?;
            Some((cache.layout, cache.composition, cache.shadow))
        }
        #[cfg(not(feature = "layers"))]
        {
            let _ = index;
            None
        }
    }
    pub fn group_source(&self, index: u8) -> Option<Rect> {
        #[cfg(feature = "layers")]
        {
            Some(self.layers.as_ref()?.get(usize::from(index))?.source)
        }
        #[cfg(not(feature = "layers"))]
        {
            let _ = index;
            None
        }
    }
    pub fn group_backdrop_end(&self, index: u8) -> Option<usize> {
        #[cfg(feature = "layers")]
        {
            let l = self.layers.as_ref()?.get(usize::from(index))?;
            Some(l.backdrop_end)
        }
        #[cfg(not(feature = "layers"))]
        {
            let _ = index;
            None
        }
    }
    pub fn as_slice(&self) -> &[PaintCmd] {
        &self.cmds[..self.count]
    }

    fn validate_cmd(cmd: PaintCmd) -> Result<bool, BuildError> {
        use crate::capacity::{BITMAPS, ICONS, MASKS, MAX_SPARKLINES, PATHS, SHADOWS, VECTORS};
        match cmd {
            PaintCmd::Icon {
                kind: IconKind::Custom,
                ..
            } => return Err(BuildError::UnsupportedEffect),
            PaintCmd::Icon { .. } if !ICONS => return Err(BuildError::UnsupportedEffect),
            PaintCmd::Sparkline { .. } if MAX_SPARKLINES == 0 => {
                return Err(BuildError::Sparklines);
            }
            PaintCmd::Shadow { .. }
            | PaintCmd::WideRoundShadow { .. }
            | PaintCmd::OutlineShadow { .. }
                if !SHADOWS =>
            {
                return Err(BuildError::UnsupportedEffect);
            }
            PaintCmd::Bitmap { .. }
            | PaintCmd::Surface { .. }
            | PaintCmd::AlphaMask { .. }
            | PaintCmd::BitMatrix { .. }
                if !BITMAPS =>
            {
                return Err(BuildError::UnsupportedEffect);
            }
            PaintCmd::Line { .. }
            | PaintCmd::Circle { .. }
            | PaintCmd::Arc { .. }
            | PaintCmd::GradientRect { .. }
                if !VECTORS =>
            {
                return Err(BuildError::UnsupportedEffect);
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::GradientArea { .. }
            | PaintCmd::RampArc { .. }
            | PaintCmd::RampRect { .. }
            | PaintCmd::RampCorners { .. }
                if !VECTORS =>
            {
                return Err(BuildError::UnsupportedEffect);
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::RampPath { .. } if !VECTORS || !PATHS => {
                return Err(BuildError::UnsupportedEffect);
            }
            PaintCmd::StaticPath { .. }
            | PaintCmd::PathRing { .. }
            | PaintCmd::PathRun { .. }
            | PaintCmd::PathEdges { .. }
                if !PATHS =>
            {
                return Err(BuildError::UnsupportedEffect);
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::PathRadial { .. } => {
                if !PATHS || !cfg!(feature = "surfaces") {
                    return Err(BuildError::UnsupportedEffect);
                }
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::SmoothRoundedRect { .. }
            | PaintCmd::RadialGradient { .. }
            | PaintCmd::GradientBorder { .. } => {
                if !cfg!(feature = "surfaces") {
                    return Err(BuildError::UnsupportedEffect);
                }
            }
            #[cfg(feature = "surfaces")]
            PaintCmd::RevealGroup { .. } => {
                if !cfg!(feature = "surfaces") || !MASKS || crate::capacity::MAX_EFFECTS == 0 {
                    return Err(BuildError::UnsupportedEffect);
                }
                return Ok(true);
            }
            PaintCmd::MaskGroup { .. } => {
                if !MASKS || crate::capacity::MAX_EFFECTS == 0 {
                    return Err(BuildError::UnsupportedEffect);
                }
                return Ok(true);
            }
            _ => {}
        }
        Ok(false)
    }

    pub fn push(&mut self, cmd: PaintCmd) -> Result<(), BuildError> {
        if self.count >= MAX_COMMANDS {
            return Err(BuildError::Commands);
        }
        if Self::validate_cmd(cmd)? {
            self.has_masks.fill(true);
        }
        self.cmd_y_mask[self.count] = cmd_strip_mask(&cmd);
        self.cmds[self.count] = cmd;
        self.count += 1;
        Ok(())
    }
}

impl Default for CommandList {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(feature = "layers"))]
pub(super) struct PreflightState {
    #[cfg(feature = "shaped-inline")]
    text_bytes: usize,
    pub count: usize,
    pub root_bg: Rgb565,
    pub effect_error_key: Option<crate::view::Key>,
}

#[cfg(not(feature = "layers"))]
impl PreflightState {
    const ZERO: Self = Self {
        #[cfg(feature = "shaped-inline")]
        text_bytes: 0,
        count: 0,
        root_bg: Rgb565::new(0, 0, 0),
        effect_error_key: None,
    };
}

pub(super) enum CmdSink<'a> {
    Write(&'a mut CommandList),
    #[cfg(all(feature = "output-routing", liuli_output_palette))]
    Palette(&'a palette::Capture<'a>),
    #[cfg(all(feature = "output-routing", liuli_output_behavior))]
    Behavior(&'a behavior::Capture<'a>),
    #[cfg(not(feature = "layers"))]
    Preflight(&'a mut PreflightState),
}

impl CmdSink<'_> {
    #[cfg(feature = "shaped-inline")]
    #[allow(clippy::too_many_arguments)]
    fn push_text_run(
        &mut self,
        pos: Point,
        clip: Rect,
        text: &str,
        color: Rgb565,
        wrap_width: u16,
        font: FontId,
        packed_style: u8,
    ) -> Result<(), BuildError> {
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        if let Self::Behavior(capture) = self {
            return capture.text_run(pos, clip, text, color, wrap_width, font, packed_style);
        }
        let used = match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(_) => return Err(BuildError::Commands),
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(_) => return Err(BuildError::Commands),
            Self::Write(out) => out.text_runs.as_ref().map_or(0, |v| v.len()),
            #[cfg(not(feature = "layers"))]
            Self::Preflight(p) => p.text_bytes,
        };
        let end = used
            .checked_add(text.len())
            .filter(|&n| n <= crate::capacity::MAX_TEXT_BYTES && n <= usize::from(u16::MAX))
            .ok_or(BuildError::TextBytes)?;
        #[allow(irrefutable_let_patterns)] // With layers enabled only the write pass is used.
        if let Self::Write(out) = self {
            out.text_runs
                .items()
                .try_reserve_exact(text.len())
                .map_err(|_| BuildError::TextBytes)?;
        }
        self.push(PaintCmd::TextRun {
            pos,
            clip,
            color,
            wrap_width,
            font,
            packed_style,
            start: used as u16,
            len: (end - used) as u16,
        })?;
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(_) => return Err(BuildError::Commands),
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(_) => return Err(BuildError::Commands),
            Self::Write(out) => out.text_runs.items().extend_from_slice(text.as_bytes()),
            #[cfg(not(feature = "layers"))]
            Self::Preflight(p) => p.text_bytes = end,
        }
        Ok(())
    }
    fn reborrow(&mut self) -> CmdSink<'_> {
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(p) => CmdSink::Palette(p),
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(p) => CmdSink::Behavior(p),
            Self::Write(out) => CmdSink::Write(&mut **out),
            #[cfg(not(feature = "layers"))]
            Self::Preflight(p) => CmdSink::Preflight(&mut **p),
        }
    }
    #[cfg(feature = "page-transitions")]
    fn set_stage(&mut self, rect: Rect, range: (u16, u16)) {
        #[allow(unreachable_patterns)]
        match self {
            Self::Write(out) => {
                out.stage_rect = rect;
                out.stage_range = range;
            }
            _ => {}
        }
    }

    fn reset(&mut self, screen: Rect) {
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(_) => {}
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(_) => {}
            Self::Write(out) => {
                out.reset();
                out.screen = screen;
            }
            #[cfg(not(feature = "layers"))]
            Self::Preflight(p) => {
                p.count = 0;
                #[cfg(feature = "shaped-inline")]
                {
                    p.text_bytes = 0;
                }
                p.root_bg = Rgb565::new(0, 0, 0);
                p.effect_error_key = None;
            }
        }
    }

    #[inline]
    fn count(&self) -> usize {
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(p) => usize::from(p.next.get()),
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(p) => usize::from(p.next.get()),
            Self::Write(out) => out.count,
            #[cfg(not(feature = "layers"))]
            Self::Preflight(p) => p.count,
        }
    }

    #[inline]
    fn root_bg(&self) -> Rgb565 {
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(p) => p.root_bg,
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(p) => p.root_bg,
            Self::Write(out) => out.root_bg,
            #[cfg(not(feature = "layers"))]
            Self::Preflight(p) => p.root_bg,
        }
    }

    #[inline]
    fn set_root_bg(&mut self, root_bg: Rgb565) {
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(_) => {}
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(_) => {}
            Self::Write(out) => out.root_bg = root_bg,
            #[cfg(not(feature = "layers"))]
            Self::Preflight(p) => p.root_bg = root_bg,
        }
    }

    #[inline]
    fn set_effect_error_key(&mut self, key: Option<crate::view::Key>) {
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(_) => {}
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(_) => {}
            Self::Write(out) => out.effect_error_key = key,
            #[cfg(not(feature = "layers"))]
            Self::Preflight(p) => p.effect_error_key = key,
        }
    }

    #[cfg(not(feature = "layers"))]
    #[inline]
    fn effect_error_key(&self) -> Option<crate::view::Key> {
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(_) => None,
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(_) => None,
            Self::Write(out) => out.effect_error_key,
            #[cfg(not(feature = "layers"))]
            Self::Preflight(p) => p.effect_error_key,
        }
    }

    #[inline]
    fn push(&mut self, cmd: PaintCmd) -> Result<(), BuildError> {
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(p) => p.push(cmd),
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(p) => p.push(cmd),
            Self::Write(out) => out.push(cmd),
            #[cfg(not(feature = "layers"))]
            Self::Preflight(p) => {
                if p.count >= MAX_COMMANDS {
                    return Err(BuildError::Commands);
                }
                let _ = CommandList::validate_cmd(cmd)?;
                p.count += 1;
                Ok(())
            }
        }
    }

    #[cfg(feature = "owned-images")]
    fn push_surface(
        &mut self,
        rect: Rect,
        clip: Rect,
        source: alloc::sync::Arc<crate::bitmap::OwnedBitmap>,
        angle: u8,
        fit: crate::bitmap::ImageFit,
        alpha: u8,
    ) -> Result<(), BuildError> {
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(_) => return Err(BuildError::Commands),
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(capture) => {
                #[cfg(liuli_output_widget)]
                {
                    capture.surface(rect, clip, source, angle, fit, alpha)
                }
                #[cfg(not(liuli_output_widget))]
                {
                    let _ = capture;
                    Err(BuildError::Commands)
                }
            }
            Self::Write(out) => {
                if out.count >= MAX_COMMANDS {
                    return Err(BuildError::Commands);
                }
                let surfaces = out.surfaces.items();
                let index = surfaces.len() as u16;
                surfaces.push(source);
                out.push(PaintCmd::Surface {
                    rect,
                    clip,
                    index,
                    alpha,
                    angle,
                    fit,
                })
            }
            #[cfg(not(feature = "layers"))]
            Self::Preflight(p) => {
                drop(source);
                if p.count >= MAX_COMMANDS {
                    return Err(BuildError::Commands);
                }
                let _ = CommandList::validate_cmd(PaintCmd::Surface {
                    rect,
                    clip,
                    index: 0,
                    alpha,
                    angle,
                    fit,
                })?;
                p.count += 1;
                Ok(())
            }
        }
    }

    fn patch_group_end(&mut self, start: usize, end: u16) {
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(_) => {}
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(_) => {}
            Self::Write(out) => match &mut out.cmds[start] {
                PaintCmd::Group { end: limit, .. } | PaintCmd::MaskGroup { end: limit, .. } => {
                    *limit = end;
                }
                #[cfg(feature = "surfaces")]
                PaintCmd::RevealGroup { end: limit, .. } => {
                    *limit = end;
                }
                _ => {}
            },
            #[cfg(not(feature = "layers"))]
            Self::Preflight(_) => {}
        }
    }

    #[cfg(feature = "layers")]
    #[inline]
    fn as_list_mut(&mut self) -> &mut CommandList {
        match self {
            #[cfg(all(feature = "output-routing", liuli_output_palette))]
            Self::Palette(_) => unreachable!("only scene emission accesses layer storage"),
            #[cfg(all(feature = "output-routing", liuli_output_behavior))]
            Self::Behavior(_) => unreachable!("only scene emission accesses layer storage"),
            Self::Write(out) => out,
        }
    }
}

pub trait SceneResources {
    /// Visible scroll viewports and their content offsets in logical screen coordinates.
    #[cfg(feature = "scroll-copy")]
    fn visit_scrolls(&self, _visit: &mut dyn FnMut(Key, Rect, Point)) {}
    fn geometry(&self, _slot: u16) -> Option<&'static crate::composition::WidgetGeometry> {
        None
    }
    fn text(&self, id: TextId) -> &str;
    fn sparkline(&self, series: u8) -> &[i16];
}

impl SceneResources for RetainedTree {
    #[cfg(feature = "scroll-copy")]
    fn visit_scrolls(&self, visit: &mut dyn FnMut(Key, Rect, Point)) {
        for (slot, n) in self.nodes.iter().enumerate() {
            if !n.occupied || n.visible_rect.is_empty() {
                continue;
            }
            let (vp_rect, offset) = match n.kind {
                NodeKind::ScrollY => (
                    n.layout_rect.intersect(n.clip_rect),
                    Point::new(0, n.scroll_y),
                ),
                NodeKind::ScrollX => {
                    let off = if n.props.is_rtl() {
                        -n.scroll_y
                    } else {
                        n.scroll_y
                    };
                    (n.layout_rect.intersect(n.clip_rect), Point::new(off, 0))
                }
                NodeKind::TabBar => {
                    let pad = n.props.padding;
                    let content = n.layout_rect.inset(
                        pad.left.into(),
                        pad.top.into(),
                        pad.right.into(),
                        pad.bottom.into(),
                    );
                    let vp = crate::layout::tabs::tab_bar_viewport(self, slot as u16, content);
                    let off = if n.props.is_rtl() {
                        -n.scroll_y
                    } else {
                        n.scroll_y
                    };
                    (vp.intersect(n.clip_rect), Point::new(off, 0))
                }
                _ => continue,
            };
            if !vp_rect.is_empty() {
                visit(n.key, vp_rect, offset);
            }
        }
    }
    fn geometry(&self, slot: u16) -> Option<&'static crate::composition::WidgetGeometry> {
        self.nodes
            .get(usize::from(slot))
            .and_then(|n| n.props.geometry)
    }
    #[inline]
    fn text(&self, id: TextId) -> &str {
        let idx = id.0 as usize;
        if idx < MAX_NODES && self.nodes[idx].occupied {
            self.text_str(self.nodes[idx].props.text())
        } else {
            ""
        }
    }

    #[inline]
    fn sparkline(&self, series: u8) -> &[i16] {
        self.sparklines.slice(series)
    }
}

pub struct SliceSceneResources<'a> {
    pub texts: &'a [&'a str],
    pub sparklines: &'a [&'a [i16]],
}

impl<'a> SliceSceneResources<'a> {
    pub const EMPTY: Self = Self {
        texts: &[],
        sparklines: &[],
    };
}

impl SceneResources for SliceSceneResources<'_> {
    #[inline]
    fn text(&self, id: TextId) -> &str {
        self.texts.get(id.0 as usize).copied().unwrap_or("")
    }

    #[inline]
    fn sparkline(&self, series: u8) -> &[i16] {
        self.sparklines.get(series as usize).copied().unwrap_or(&[])
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct PaintFocusInfo {
    pub focused_slot: Option<u16>,
    pub ring_visible: bool,
    pub editing: bool,
    pub edit_segment: u8,
    #[cfg(feature = "interactions")]
    pub hovered_slot: Option<u16>,
    #[cfg(feature = "interactions")]
    pub hover_pos: Option<Point>,
    #[cfg(feature = "interactions")]
    pub press_origin_slot: Option<u16>,
    #[cfg(feature = "interactions")]
    pub press_origin_local: Point,
}

impl PaintFocusInfo {
    pub const EMPTY: Self = Self {
        focused_slot: None,
        ring_visible: false,
        editing: false,
        edit_segment: 0,
        #[cfg(feature = "interactions")]
        hovered_slot: None,
        #[cfg(feature = "interactions")]
        hover_pos: None,
        #[cfg(feature = "interactions")]
        press_origin_slot: None,
        #[cfg(feature = "interactions")]
        press_origin_local: Point::new(0, 0),
    };
}

pub(crate) struct RetainedOrder<'a> {
    tree: &'a RetainedTree,
    cursors: [Siblings; MAX_DEPTH + 2],
}

#[derive(Clone, Copy)]
struct Siblings {
    next: SlotLink,
    #[cfg(any(feature = "overlays", feature = "layout-plus"))]
    z: i16,
    #[cfg(any(feature = "overlays", feature = "layout-plus"))]
    next_z: i16,
}

impl Siblings {
    const EMPTY: Self = Self {
        next: SlotLink::NONE,
        #[cfg(any(feature = "overlays", feature = "layout-plus"))]
        z: 256,
        #[cfg(any(feature = "overlays", feature = "layout-plus"))]
        next_z: 256,
    };

    fn next(&mut self, tree: &RetainedTree, _slot: u16) -> Option<u16> {
        loop {
            while let Some(child) = self.next.get() {
                let node = &tree.nodes[child];
                self.next = node.next_sibling;
                if !node.occupied || !node.props.visible()
                    || (crate::node::HAS_OVERLAY_POOL && node.kind == NodeKind::Modal) { continue; }
                #[cfg(any(feature = "overlays", feature = "layout-plus"))]
                {
                    let z = tree.child_effective_z(tree.nodes[usize::from(_slot)].kind, child);
                    if z != self.z {
                        if z > self.z { self.next_z = self.next_z.min(z); }
                        continue;
                    }
                }
                return Some(child as u16);
            }
            #[cfg(any(feature = "overlays", feature = "layout-plus"))]
            if self.next_z <= i16::from(i8::MAX) {
                self.z = self.next_z;
                self.next_z = 256;
                self.next = tree.nodes[usize::from(_slot)].first_child;
                continue;
            }
            return None;
        }
    }
}

impl<'a> RetainedOrder<'a> {
    pub(crate) fn new(tree: &'a RetainedTree) -> Self {
        Self { tree, cursors: [Siblings::EMPTY; MAX_DEPTH + 2] }
    }
}

impl PageOrder for RetainedOrder<'_> {
    fn first_child(&mut self, slot: u16, depth: usize) -> Result<Option<u16>, BuildError> {
        let node = &self.tree.nodes[usize::from(slot)];
        let mut cursor = Siblings {
            next: node.first_child,
            #[cfg(any(feature = "overlays", feature = "layout-plus"))]
            z: min_child_z(self.tree, node.kind, node.first_child),
            ..Siblings::EMPTY
        };
        let child = cursor.next(self.tree, slot);
        if child.is_some() {
            if depth + 1 >= self.cursors.len() { return Err(BuildError::Depth); }
            self.cursors[depth] = cursor;
        }
        Ok(child)
    }
    fn next_sibling(&mut self, parent: u16, _: u16, depth: usize) -> Option<u16> {
        self.cursors[depth].next(self.tree, parent)
    }
    fn parent(&self, child: u16) -> u16 {
        self.tree.nodes[usize::from(child)].parent.get_u16().unwrap()
    }
}

#[cfg(any(feature = "overlays", feature = "layout-plus"))]
fn min_child_z(tree: &RetainedTree, parent_kind: NodeKind, first_child: SlotLink) -> i16 {
    let mut best = 256i16;
    let mut link = first_child;
    while let Some(idx) = link.get() {
        let cn = &tree.nodes[idx];
        if cn.occupied
            && cn.props.visible()
            && (!crate::node::HAS_OVERLAY_POOL || cn.kind != NodeKind::Modal)
        {
            best = best.min(tree.child_effective_z(parent_kind, idx));
        }
        link = cn.next_sibling;
    }
    best
}

fn portal_ancestors_visible(tree: &RetainedTree, slot: usize) -> bool {
    let mut cur = tree.nodes[slot].parent;
    while let Some(p) = cur.get() {
        let pn = &tree.nodes[p];
        if !pn.occupied || !pn.props.visible() {
            return false;
        }
        cur = pn.parent;
    }
    true
}

fn next_portal_overlay_slot(tree: &RetainedTree, done: &mut u16) -> Option<u16> {
    let slots = tree.overlay_slots();
    let mut best: Option<(i16, usize, u16)> = None;
    for (idx, link) in slots.iter().enumerate() {
        let bit = 1u16 << idx;
        if (*done & bit) != 0 {
            continue;
        }
        let Some(slot) = link.get() else {
            *done |= bit;
            continue;
        };
        let n = &tree.nodes[slot];
        if !n.occupied || !n.props.visible() || !portal_ancestors_visible(tree, slot) {
            *done |= bit;
            continue;
        }
        #[cfg(feature = "overlays")]
        let z = i16::from(tree.layout_extras.z_index(slot));
        #[cfg(not(feature = "overlays"))]
        let z = 0i16;
        if best.is_none_or(|(bz, _, _)| z < bz) {
            best = Some((z, idx, slot as u16));
        }
    }
    if let Some((_, idx, slot)) = best {
        *done |= 1u16 << idx;
        Some(slot)
    } else {
        None
    }
}

/// Current interaction and animation state delivered to `App::paint_override` and `paint_custom`.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct PaintState {
    pub pressed: bool,
    pub focused: bool,
    pub editing: bool,
    pub edit_segment: Option<u8>,
    pub checked: bool,
    pub enabled: bool,
    #[cfg(feature = "interactions")]
    pub hovered: bool,
    /// Widget-local press point if available (retained across release for exit ripple effects).
    #[cfg(feature = "interactions")]
    pub press_origin: Option<Point>,
    /// Widget-local cursor hover point (`interactions` feature), populated for all nodes including proximity siblings.
    #[cfg(feature = "interactions")]
    pub hover_origin: Option<Point>,
    /// Current normalized state transition, or the legacy custom channel when unbound.
    pub anim_progress: i32,
}

impl PaintState {
    /// Center of widget bounds if no pointer press origin was captured (e.g. keyboard activation).
    #[inline]
    pub fn ink_origin(&self, size: Size) -> Point {
        #[cfg(feature = "interactions")]
        if let Some(p) = self.press_origin {
            return p;
        }
        Point::new((size.width / 2) as i32, (size.height / 2) as i32)
    }

    /// Widget-local hover point relative to the node's layout bounds, if a pointer hover position is active.
    #[inline]
    pub const fn hover_origin(&self) -> Option<Point> {
        #[cfg(feature = "interactions")]
        {
            self.hover_origin
        }
        #[cfg(not(feature = "interactions"))]
        {
            None
        }
    }
}

/// Result returned by `App::paint_override`.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum PaintOverride {
    /// Proceed with the widget's default painting after the hook returns.
    #[default]
    Default = 0,
    /// Skip default widget painting (override handled everything).
    Handled = 1,
}

/// Part bounds use the same local coordinates as the canvas. Moving strip
/// indicators use the strip as their origin, including during retargeting.
#[cfg(feature = "part-painters")]
pub use crate::part_style::IconPainter;
#[cfg(feature = "part-painters")]
#[derive(Copy, Clone, Debug)]
pub struct PaintPart {
    pub role: crate::part_style::WidgetPart,
    pub bounds: Rect,
    pub color: Rgb565,
    pub alpha: u8,
}
#[cfg(feature = "part-painters")]
#[derive(Debug)]
pub struct PartPainter(
    pub fn(PaintPart, &StoredProps, &mut WidgetCanvas<'_>) -> Result<PaintOverride, BuildError>,
);
#[cfg(feature = "part-painters")]
impl PartialEq for PartPainter {
    fn eq(&self, rhs: &Self) -> bool {
        core::ptr::eq(self, rhs)
    }
}
#[cfg(feature = "part-painters")]
impl Eq for PartPainter {}

#[derive(Copy, Clone)]
struct BuiltinPaintCtx<'a> {
    composition: Option<&'static crate::composition::SurfaceComposition>,
    tree: &'a RetainedTree,
    measurer: Option<&'a dyn crate::layout::TextMeasurer>,
    node: &'a RetainedNode,
    text: &'a crate::node::TextCache,
    anims: &'a AnimPool,
    focus: PaintFocusInfo,
    screen: Rect,
    part: &'a ResolvedParts,
    slot: u16,
    root_bg: Rgb565,
    in_tab_bar: bool,
    state: PaintState,
}

impl<'a> BuiltinPaintCtx<'a> {
    #[inline]
    fn is_hovered(&self) -> bool {
        #[cfg(feature = "interactions")]
        {
            self.state.hovered
        }
        #[cfg(not(feature = "interactions"))]
        {
            false
        }
    }

    #[inline]
    fn state_fg(&self) -> Rgb565 {
        resolve_state_fg_with(self.node, self.part, self.is_hovered())
    }

    #[inline]
    fn state_bg(&self) -> Option<Rgb565> {
        resolve_state_bg_with(self.node, self.part, self.root_bg, self.is_hovered())
    }

    fn canvas<'b>(self, bounds: Rect, clip: Rect, commands: CmdSink<'b>) -> WidgetCanvas<'b>
    where
        'a: 'b,
    {
        let mut clip_stack = [Rect::ZERO; MAX_CLIP_DEPTH];
        clip_stack[0] = bounds.intersect(clip);
        WidgetCanvas {
            bounds,
            clip_stack,
            clip_depth: 1,
            commands,
            pressed: self.state.pressed,
            state: self.state,
            slot: self.slot,
            ctx: self,
        }
    }
    #[inline]
    #[allow(unused_variables)]
    fn paint_part(
        &self,
        role: crate::part_style::WidgetPart,
        bounds: Rect,
        clip: Rect,
        color: Rgb565,
        alpha: u8,
        out: &mut CmdSink<'_>,
    ) -> Result<PaintOverride, BuildError> {
        self.paint_part_at(self.node.layout_rect, role, bounds, clip, color, alpha, out)
    }

    #[inline]
    #[allow(unused_variables, clippy::too_many_arguments)]
    fn paint_part_at(
        &self,
        origin: Rect,
        role: crate::part_style::WidgetPart,
        bounds: Rect,
        clip: Rect,
        color: Rgb565,
        alpha: u8,
        out: &mut CmdSink<'_>,
    ) -> Result<PaintOverride, BuildError> {
        #[cfg(feature = "part-painters")]
        if let Some(painter) = self.part.painter() {
            let local = Rect::new(
                bounds.x.saturating_sub(origin.x),
                bounds.y.saturating_sub(origin.y),
                bounds.w,
                bounds.h,
            );
            return self
                .tree
                .with_candidate_props(self.slot as usize, &self.node.props, |props| {
                    (painter.0)(
                        PaintPart {
                            role,
                            bounds: local,
                            color,
                            alpha,
                        },
                        props,
                        &mut self.canvas(origin, clip, out.reborrow()),
                    )
                });
        }
        Ok(PaintOverride::Default)
    }
}

use crate::capacity::MAX_CLIP_DEPTH;

/// Coordinates supplied to drawing methods are relative to the widget's `bounds`.
pub struct WidgetCanvas<'a> {
    bounds: Rect,
    clip_stack: [Rect; MAX_CLIP_DEPTH],
    clip_depth: u8,
    commands: CmdSink<'a>,
    pub pressed: bool,
    pub state: PaintState,
    slot: u16,
    ctx: BuiltinPaintCtx<'a>,
}

impl<'a> WidgetCanvas<'a> {
    /// Whether this node or an ancestor declared 1-bit monochrome presentation.
    #[inline]
    pub const fn is_monochrome(&self) -> bool {
        self.ctx.node.props.monochrome()
    }

    /// Read the current value of custom animation channel `0..=3` for this node, if active or cached.
    #[inline]
    pub fn custom_anim(&self, channel: u8) -> Option<i32> {
        let prop = AnimProp::custom(channel);
        if let Some(v) = self.ctx.anims.active_cached_value(self.ctx.node.key, prop) {
            return Some(v);
        }
        #[cfg(feature = "widget-behaviors")]
        if let Some(target) = self
            .ctx
            .tree
            .layout_extras
            .custom_target(usize::from(self.slot), channel)
        {
            return Some(target);
        }
        self.ctx.anims.cached_value(self.ctx.node.key, prop)
    }

    #[inline]
    pub fn size(&self) -> crate::geometry::Size {
        self.bounds.size()
    }

    /// Resolved geometric silhouette in widget-local coordinates, including dynamic corner morphing.
    pub fn body_silhouette(&self) -> crate::composition::BodySilhouette {
        let mut sil = resolve_node_silhouette(
            self.ctx.node,
            self.ctx.composition,
            self.ctx.part,
            self.ctx.anims,
            self.state.focused,
        );
        sil.bounds = sil.bounds.translate(-self.bounds.x, -self.bounds.y);
        sil
    }

    /// The main silhouette's bounding box and outline in widget-local coordinates.
    pub fn body_outline(&self) -> (Rect, crate::composition::Outline) {
        let sil = self.body_silhouette();
        (sil.bounds, sil.outline)
    }
    /// The same merged part styles and state colors used by built-in painting.
    pub fn parts(&self) -> &ResolvedParts {
        self.ctx.part
    }

    /// Paint the track or indicator of a dial. Both sample the complete dial scale.
    #[allow(clippy::too_many_arguments)]
    pub fn dial_band(
        &mut self,
        role: WidgetPart,
        center: Point,
        radius: u16,
        angles: crate::composition::DialAngles,
        sweep: i16,
        width: u8,
        fallback: Rgb565,
        outline: bool,
    ) -> Result<(), BuildError> {
        if sweep == 0 || width == 0 {
            return Ok(());
        }
        let fill = self.parts().fill(role);
        let color = match fill {
            Some(PartFill::Solid(c)) => *c,
            _ => fallback,
        };
        let bounds = arc_bounds(self.point_global(center), radius, width);
        if self.ctx.paint_part(
            role,
            bounds,
            self.current_clip(),
            color,
            15,
            &mut self.commands,
        )? == PaintOverride::Handled
        {
            return Ok(());
        }
        match fill {
            Some(PartFill::Transparent) => Ok(()),
            #[cfg(feature = "surfaces")]
            Some(PartFill::Gradient(gradient)) if !self.is_monochrome() => {
                self.commands.push(PaintCmd::RampArc {
                    center: self.point_global(center),
                    clip: self.current_clip(),
                    gradient,
                    angles,
                    sweep,
                    width,
                    radius,
                })
            }
            _ if outline && (self.is_monochrome() || fill.is_none()) => {
                self.circle(center, radius, None, Some(self.ctx.state_fg()), 1)
            }
            _ => self.arc(
                center,
                radius,
                angles.start_deg(),
                sweep,
                width,
                true,
                color,
            ),
        }?;
        let (border, edge_width) = self.parts().part_border(role, None, 0);
        if let Some(color) = border
            && edge_width != 0
        {
            self.commands.push(PaintCmd::Arc {
                center: self.point_global(center),
                clip: self.current_clip(),
                radius,
                start_deg: angles.start_deg(),
                sweep_deg: sweep,
                width,
                color,
                cap_round: true,
                edge_width,
                alpha: 15,
            })?;
        }
        Ok(())
    }

    /// Paint a rounded part using the same fill and clipping rules as a native slider.
    #[allow(clippy::too_many_arguments)]
    pub fn part_rect(
        &mut self,
        role: WidgetPart,
        bounds: Rect,
        radius: u8,
        fill: Option<Rgb565>,
        border: Option<Rgb565>,
        width: u8,
    ) -> Result<(), BuildError> {
        let rect = self.to_global(bounds);
        let clip = self.current_clip();
        rounded_part(
            &self.ctx,
            &mut self.commands,
            role,
            rect,
            clip,
            bounds.w,
            radius,
            fill,
            border,
            width,
        )
    }

    /// A circular part, used for dial plates and handles. A border is independent of its fill.
    pub fn part_disc(
        &mut self,
        role: WidgetPart,
        center: Point,
        radius: u16,
        fallback: Option<Rgb565>,
        border: Option<Rgb565>,
        width: u8,
    ) -> Result<(), BuildError> {
        let (border, width) = self.parts().part_border(role, border, width);
        let fill = self.parts().fill(role);
        if fill.is_none() && fallback.is_none() && border.is_none() && !self.parts().has_painter() {
            return Ok(());
        }
        let d = u32::from(radius) * 2 + 1;
        let rect = self.to_global(Rect::new(
            center.x - i32::from(radius),
            center.y - i32::from(radius),
            d,
            d,
        ));
        let clip = self.current_clip();
        let color = match fill {
            Some(PartFill::Solid(c)) => Some(*c),
            Some(PartFill::Transparent) => None,
            _ => fallback,
        };
        if self.ctx.paint_part(
            role,
            rect,
            clip,
            color.unwrap_or(self.ctx.root_bg),
            15,
            &mut self.commands,
        )? == PaintOverride::Handled
        {
            return Ok(());
        }
        #[cfg(feature = "surfaces")]
        if let Some(PartFill::Gradient(gradient)) = fill
            && !self.is_monochrome()
        {
            self.commands.push(PaintCmd::RampRect {
                rect,
                clip,
                gradient,
                rtl: false,
                span: d,
                radius,
            })?;
            return self.circle(center, radius, None, border, width);
        }
        self.circle(center, radius, color, border, width)
    }

    pub fn foreground(&self) -> Rgb565 {
        self.ctx.state_fg()
    }

    pub fn background(&self) -> Option<Rgb565> {
        self.ctx.state_bg()
    }

    /// Draw the themed selection part in widget-local coordinates. A composite widget
    /// animating one shared marker can supply its interpolated anchor as `control`.
    pub fn selection_indicator(&mut self, control: Rect, content: Rect) -> Result<(), BuildError> {
        let control = self.to_global(control);
        let content = self.to_global(content);
        let clip = self.current_clip();
        paint_selection(
            &mut self.commands,
            &self.ctx,
            control,
            content,
            clip,
            self.ctx.node.props.accent,
            self.state.checked,
            selection_progress(self.ctx.node, self.ctx.anims),
        )
    }

    #[cfg(feature = "part-painters")]
    pub fn paint_part(&mut self, part: PaintPart) -> Result<PaintOverride, BuildError> {
        self.ctx.paint_part(
            part.role,
            self.to_global(part.bounds),
            self.current_clip(),
            part.color,
            part.alpha,
            &mut self.commands,
        )
    }

    /// Local x coordinates of the thumb center at the minimum and maximum values.
    pub fn slider_track_span(&self) -> (i32, i32) {
        let size = self.size();
        let part = self.parts();
        let (w, _) = part.slider_knob_size(size);
        let left = (w / 2) as i32;
        (left, left + (size.width - w) as i32)
    }

    #[inline]
    fn current_clip(&self) -> Rect {
        let idx = (self.clip_depth as usize)
            .saturating_sub(1)
            .min(MAX_CLIP_DEPTH - 1);
        self.clip_stack[idx]
    }

    /// Push a widget-local sub-clip rectangle onto the 4-level clip stack.
    pub fn push_clip(&mut self, rect: Rect) -> bool {
        let depth = self.clip_depth as usize;
        if depth >= MAX_CLIP_DEPTH {
            return false;
        }
        let next = rect
            .translate(self.bounds.x, self.bounds.y)
            .intersect(self.current_clip());
        self.clip_stack[depth] = next;
        self.clip_depth += 1;
        true
    }

    /// Pop the top sub-clip pushed by `push_clip`.
    pub fn pop_clip(&mut self) {
        if self.clip_depth > 1 {
            self.clip_depth -= 1;
        }
    }

    #[inline]
    fn to_global(&self, rect: Rect) -> Rect {
        Rect::new(
            self.bounds.x.saturating_add(rect.x),
            self.bounds.y.saturating_add(rect.y),
            rect.w,
            rect.h,
        )
    }

    #[inline]
    fn point_global(&self, p: Point) -> Point {
        Point::new(
            self.bounds.x.saturating_add(p.x),
            self.bounds.y.saturating_add(p.y),
        )
    }

    #[cfg(feature = "owned-images")]
    pub fn surface(
        &mut self,
        rect: Rect,
        source: alloc::sync::Arc<crate::bitmap::OwnedBitmap>,
        angle: u8,
        alpha: u8,
    ) -> Result<(), BuildError> {
        self.surface_fit(rect, source, crate::bitmap::ImageFit::Fill, angle, alpha)
    }

    #[cfg(feature = "owned-images")]
    pub fn surface_fit(
        &mut self,
        rect: Rect,
        source: alloc::sync::Arc<crate::bitmap::OwnedBitmap>,
        fit: crate::bitmap::ImageFit,
        angle: u8,
        alpha: u8,
    ) -> Result<(), BuildError> {
        let clip = self.current_clip();
        let rect = rect.translate(self.bounds.x, self.bounds.y);
        if alpha == 0 || !rect.intersects(clip) {
            return Ok(());
        }
        self.commands
            .push_surface(rect, clip, source, angle, fit, alpha.min(15))
    }

    pub fn bitmap(
        &mut self,
        rect: Rect,
        source: &'static crate::bitmap::Bitmap,
        angle: u8,
        alpha: u8,
    ) -> Result<(), BuildError> {
        self.bitmap_fit(rect, source, crate::bitmap::ImageFit::Fill, angle, alpha)
    }

    pub fn bitmap_fit(
        &mut self,
        rect: Rect,
        source: &'static crate::bitmap::Bitmap,
        fit: crate::bitmap::ImageFit,
        angle: u8,
        alpha: u8,
    ) -> Result<(), BuildError> {
        let clip = self.current_clip();
        let rect = self.to_global(rect);
        if alpha != 0 && rect.intersects(clip) {
            self.commands.push(PaintCmd::Bitmap {
                rect,
                clip,
                source,
                angle,
                alpha: alpha.min(15),
                fit,
            })?;
        }
        Ok(())
    }

    pub fn alpha_mask(
        &mut self,
        rect: Rect,
        source: &'static crate::bitmap::Bitmap,
        color: Rgb565,
        alpha: u8,
    ) -> Result<(), BuildError> {
        let clip = self.current_clip();
        let rect = self.to_global(rect);
        if alpha != 0 && !rect.intersect(clip).is_empty() {
            self.commands.push(PaintCmd::AlphaMask {
                rect,
                clip,
                source,
                color,
                alpha: alpha.min(15),
            })?;
        }
        Ok(())
    }

    /// Emit a packed 1bpp bit-matrix block (`cols * rows <= 168`, `scale >= 1`) in a single command.
    pub fn bit_matrix_chunk(
        &mut self,
        local_pos: Point,
        cols: u8,
        rows: u8,
        scale: u8,
        fg: Rgb565,
        bits: [u8; 21],
    ) -> Result<(), BuildError> {
        if cols == 0 || rows == 0 || scale == 0 || usize::from(cols) * usize::from(rows) > 168 {
            return Err(BuildError::InvalidRange);
        }
        let g = self.to_global(Rect::new(
            local_pos.x,
            local_pos.y,
            u32::from(cols) * u32::from(scale),
            u32::from(rows) * u32::from(scale),
        ));
        let clip = self.current_clip();
        let eff = g.intersect(clip);
        if eff.is_empty() {
            return Ok(());
        }
        self.commands.push(PaintCmd::BitMatrix {
            x: g.x.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            y: g.y.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            clip: crate::geometry::CompactRect::from_rect(eff),
            fg,
            scale,
            cols,
            rows,
            bits,
        })
    }

    pub fn fill(&mut self, rect: Rect, color: Rgb565) -> Result<(), BuildError> {
        let clip = self.current_clip();
        let rect = self.to_global(rect).intersect(clip);
        if !rect.is_empty() {
            self.commands
                .push(PaintCmd::FillRect { rect, clip, color })?;
        }
        Ok(())
    }

    pub fn rounded_rect(
        &mut self,
        rect: Rect,
        color: Rgb565,
        radius: u8,
        border_color: Option<Rgb565>,
        border_width: u8,
    ) -> Result<(), BuildError> {
        let clip = self.current_clip();
        let g = self.to_global(rect);
        if !g.intersect(clip).is_empty() {
            self.commands.push(PaintCmd::FillRoundedRect {
                rect: g,
                clip,
                color,
                radius,
                border_color,
                border_width,
            })?;
        }
        Ok(())
    }

    /// Fill and/or stroke a rounded rectangle with independent corner radii (`surfaces` feature).
    #[cfg(feature = "surfaces")]
    #[allow(clippy::too_many_arguments)]
    pub fn smooth_rounded_rect(
        &mut self,
        rect: Rect,
        fill: Option<Rgb565>,
        radii: crate::composition::CornerRadii,
        border_color: Option<Rgb565>,
        border_width: u8,
        smooth: bool,
    ) -> Result<(), BuildError> {
        if fill.is_none() && (border_color.is_none() || border_width == 0) {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(rect);
        if !g.intersect(clip).is_empty() {
            self.commands.push(PaintCmd::SmoothRoundedRect {
                rect: g,
                clip,
                fill,
                border_color,
                radii: radii.to_array(),
                border_width,
                smooth,
                alpha: 15,
            })?;
        }
        Ok(())
    }

    /// Fill and/or stroke the widget's resolved [`crate::composition::BodySilhouette`].
    pub fn body_surface(
        &mut self,
        bg: Option<Rgb565>,
        border_color: Option<Rgb565>,
        border_width: u8,
    ) -> Result<(), BuildError> {
        let sil = self.body_silhouette();
        let clip = self.current_clip();
        let g = self.to_global(sil.bounds);
        emit_silhouette_surface(
            &mut self.commands,
            sil,
            g,
            clip,
            bg,
            border_color,
            border_width,
        )
    }

    pub fn gradient_rect(
        &mut self,
        rect: Rect,
        start: Rgb565,
        end: Rgb565,
        direction: u8,
        radius: u8,
    ) -> Result<(), BuildError> {
        let clip = self.current_clip();
        let g = self.to_global(rect);
        if !g.intersect(clip).is_empty() {
            self.commands.push(PaintCmd::GradientRect {
                rect: g,
                clip,
                start,
                end,
                direction,
                radius,
            })?;
        }
        Ok(())
    }

    /// Fill beneath the segment from `left` to `right`, clipped to `basis`.
    /// Each segment consumes a single command. Neighbouring segments sharing
    /// the same basis also share the gradient endpoints and dithering phase.
    #[cfg(feature = "surfaces")]
    pub fn gradient_under_line(
        &mut self,
        basis: Rect,
        left: Point,
        right: Point,
        start: Rgb565,
        end: Rgb565,
    ) -> Result<(), BuildError> {
        if right.x <= left.x || basis.is_empty() {
            return Ok(());
        }
        let rect = self.to_global(Rect::new(
            left.x,
            basis.y,
            right.x.abs_diff(left.x),
            basis.h,
        ));
        let clip = self.to_global(basis).intersect(self.current_clip());
        let cmd = PaintCmd::GradientArea {
            phase_x: (left.x.wrapping_sub(basis.x) & 3) as u8,
            rect,
            clip,
            start,
            end,
            left_y: self.bounds.y.saturating_add(left.y),
            right_y: self.bounds.y.saturating_add(right.y),
        };
        if !cmd.bounds().is_empty() {
            self.commands.push(cmd)?;
        }
        Ok(())
    }

    /// Fill a rounded or sharp rectangle with a smooth radial gradient (`surfaces` feature).
    /// `center` and `rect` are both in widget-local coordinates.
    #[cfg(feature = "surfaces")]
    #[allow(clippy::too_many_arguments)]
    pub fn radial_gradient(
        &mut self,
        rect: Rect,
        center: Point,
        radius_px: u16,
        inner_color: Rgb565,
        inner_alpha: u8,
        outer_color: Rgb565,
        outer_alpha: u8,
        corner_radius: u8,
    ) -> Result<(), BuildError> {
        if inner_alpha == 0 && outer_alpha == 0 {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(rect);
        let eff = g.intersect(clip);
        if !eff.is_empty() {
            self.commands.push(PaintCmd::RadialGradient {
                inner_alpha: inner_alpha.min(15),
                outer_alpha: outer_alpha.min(15),
                ring_width: 0,
                shape_flags: 0,
                radii: [corner_radius; 4],
                center_dx: (center.x - rect.x).clamp(i32::from(i16::MIN), i32::from(i16::MAX))
                    as i16,
                center_dy: (center.y - rect.y).clamp(i32::from(i16::MIN), i32::from(i16::MAX))
                    as i16,
                radius_px: radius_px.max(1),
                inner_color,
                outer_color,
                clip: crate::geometry::CompactRect::from_rect(eff),
                rect: g,
            })?;
        }
        Ok(())
    }

    /// Fill the widget's resolved [`crate::composition::BodySilhouette`] with a radial gradient (`surfaces` feature).
    #[cfg(feature = "surfaces")]
    #[allow(clippy::too_many_arguments)]
    pub fn body_radial_gradient(
        &mut self,
        center: Point,
        radius_px: u16,
        inner_color: Rgb565,
        inner_alpha: u8,
        outer_color: Rgb565,
        outer_alpha: u8,
    ) -> Result<(), BuildError> {
        self.emit_body_radial(
            center,
            radius_px,
            inner_color,
            inner_alpha,
            outer_color,
            outer_alpha,
            0,
            false,
        )
    }

    /// Paint an expanding uniform-alpha ink disc clipped to the widget's [`crate::composition::BodySilhouette`] (`surfaces` feature).
    #[cfg(feature = "surfaces")]
    pub fn body_ink_disc(
        &mut self,
        center: Point,
        radius_px: u16,
        color: Rgb565,
        alpha: u8,
    ) -> Result<(), BuildError> {
        self.emit_body_radial(center, radius_px, color, alpha, color, 0, 0, true)
    }

    /// Stroke the widget's resolved [`crate::composition::BodySilhouette`] with a radial spotlight border (`surfaces` feature).
    #[cfg(feature = "surfaces")]
    pub fn body_radial_border(
        &mut self,
        center: Point,
        radius_px: u16,
        color: Rgb565,
        max_alpha: u8,
        border_width: u8,
    ) -> Result<(), BuildError> {
        if border_width == 0 {
            return Ok(());
        }
        self.emit_body_radial(
            center,
            radius_px,
            color,
            max_alpha,
            color,
            0,
            border_width,
            false,
        )
    }

    #[cfg(feature = "surfaces")]
    #[allow(clippy::too_many_arguments)]
    fn emit_body_radial(
        &mut self,
        center: Point,
        radius_px: u16,
        inner_color: Rgb565,
        inner_alpha: u8,
        outer_color: Rgb565,
        outer_alpha: u8,
        ring_width: u8,
        flat_disc: bool,
    ) -> Result<(), BuildError> {
        let ia = inner_alpha.min(15);
        let oa = outer_alpha.min(15);
        if ia == 0 && oa == 0 {
            return Ok(());
        }
        let sil = self.body_silhouette();
        if sil.bounds.is_empty() {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(sil.bounds);
        let mut eff = g.intersect(clip);
        if oa == 0 {
            let r_pad = i32::from(radius_px.max(1)).saturating_add(2);
            let gc = self.point_global(center);
            let disc_box = Rect::new(
                gc.x.saturating_sub(r_pad),
                gc.y.saturating_sub(r_pad),
                (r_pad as u32).saturating_mul(2).saturating_add(1),
                (r_pad as u32).saturating_mul(2).saturating_add(1),
            );
            eff = eff.intersect(disc_box);
        }
        if eff.is_empty() {
            return Ok(());
        }
        let dx = (center.x - sil.bounds.x).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        let dy = (center.y - sil.bounds.y).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        if let crate::composition::Outline::Path(path, rule) = sil.outline {
            let ring_flags = (ring_width & 0x7F) | (u8::from(flat_disc) << 7);
            return self.commands.push(PaintCmd::PathRadial {
                alphas: (ia & 0x0F) | (oa << 4),
                ring_flags,
                rule,
                center_dx: dx,
                center_dy: dy,
                radius_px: radius_px.max(1),
                inner_color,
                outer_color,
                clip: crate::geometry::CompactRect::from_rect(eff),
                path,
                rect: g,
            });
        }
        let mut shape_flags = 0u8;
        if sil.smooth {
            shape_flags |= crate::composition::RADIAL_FLAG_SMOOTH;
        }
        if sil.is_wide_capsule() {
            shape_flags |= crate::composition::RADIAL_FLAG_WIDE_CAPSULE;
        }
        if flat_disc {
            shape_flags |= crate::composition::RADIAL_FLAG_FLAT_DISC;
        }
        self.commands.push(PaintCmd::RadialGradient {
            inner_alpha: ia,
            outer_alpha: oa,
            ring_width,
            shape_flags,
            radii: sil.effective_corners().to_array(),
            center_dx: dx,
            center_dy: dy,
            radius_px: radius_px.max(1),
            inner_color,
            outer_color,
            clip: crate::geometry::CompactRect::from_rect(eff),
            rect: g,
        })
    }

    /// Stroke a rounded border illuminated by a radial spotlight around `center` (`surfaces` feature).
    /// `center` and `rect` are both in widget-local coordinates.
    #[cfg(feature = "surfaces")]
    #[allow(clippy::too_many_arguments)]
    pub fn radial_border(
        &mut self,
        rect: Rect,
        center: Point,
        radius_px: u16,
        color: Rgb565,
        max_alpha: u8,
        corner_radius: u8,
        border_width: u8,
    ) -> Result<(), BuildError> {
        if border_width == 0 || max_alpha == 0 {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(rect);
        let eff = g.intersect(clip);
        if !eff.is_empty() {
            self.commands.push(PaintCmd::RadialGradient {
                inner_alpha: max_alpha.min(15),
                outer_alpha: 0,
                ring_width: border_width,
                shape_flags: 0,
                radii: [corner_radius; 4],
                center_dx: (center.x - rect.x).clamp(i32::from(i16::MIN), i32::from(i16::MAX))
                    as i16,
                center_dy: (center.y - rect.y).clamp(i32::from(i16::MIN), i32::from(i16::MAX))
                    as i16,
                radius_px: radius_px.max(1),
                inner_color: color,
                outer_color: color,
                clip: crate::geometry::CompactRect::from_rect(eff),
                rect: g,
            })?;
        }
        Ok(())
    }

    /// Stroke a rounded border whose stroke color follows a linear gradient (`surfaces` feature).
    #[cfg(feature = "surfaces")]
    #[allow(clippy::too_many_arguments)]
    pub fn gradient_border(
        &mut self,
        rect: Rect,
        start: Rgb565,
        end: Rgb565,
        direction: u8,
        corner_radius: u8,
        border_width: u8,
        alpha: u8,
    ) -> Result<(), BuildError> {
        if border_width == 0 || alpha == 0 {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(rect);
        if !g.intersect(clip).is_empty() {
            self.commands.push(PaintCmd::GradientBorder {
                direction,
                border_width,
                alpha_flags: alpha.min(15),
                radii: [corner_radius; 4],
                start,
                end,
                rect: g,
                clip,
            })?;
        }
        Ok(())
    }

    /// Stroke the widget's resolved [`crate::composition::BodySilhouette`] with a linear-gradient border (`surfaces` feature).
    #[cfg(feature = "surfaces")]
    pub fn body_gradient_border(
        &mut self,
        start: Rgb565,
        end: Rgb565,
        direction: u8,
        border_width: u8,
        alpha: u8,
    ) -> Result<(), BuildError> {
        let a = alpha.min(15);
        if border_width == 0 || a == 0 {
            return Ok(());
        }
        let sil = self.body_silhouette();
        if sil.bounds.is_empty() {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(sil.bounds);
        if g.intersect(clip).is_empty() {
            return Ok(());
        }
        if let crate::composition::Outline::Path(path, rule) = sil.outline {
            let mixed = crate::color::mix_rgb565(start, end, 128);
            if border_width <= 7 {
                return self.commands.push(PaintCmd::PathRing {
                    rule,
                    outer: 0,
                    inner: -(border_width as i8),
                    color: mixed,
                    path,
                    rect: g,
                    clip,
                });
            }
            return emit_path_stroke(&mut self.commands, path, rule, g, clip, border_width, mixed);
        }
        let alpha_flags = a | (u8::from(sil.smooth) << 4) | (u8::from(sil.is_wide_capsule()) << 5);
        self.commands.push(PaintCmd::GradientBorder {
            direction,
            border_width,
            alpha_flags,
            radii: sil.effective_corners().to_array(),
            start,
            end,
            rect: g,
            clip,
        })
    }

    pub fn stroke_rect(&mut self, rect: Rect, color: Rgb565, width: u8) -> Result<(), BuildError> {
        if width == 0 {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(rect);
        if !g.intersect(clip).is_empty() {
            self.commands.push(PaintCmd::StrokeRect {
                rect: g,
                clip,
                color,
                width,
            })?;
        }
        Ok(())
    }

    pub fn stroke_rounded_rect(
        &mut self,
        rect: Rect,
        color: Rgb565,
        width: u8,
        radius: u8,
    ) -> Result<(), BuildError> {
        if width == 0 {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(rect);
        if !g.intersect(clip).is_empty() {
            self.commands.push(PaintCmd::StrokeRoundedRect {
                rect: g,
                clip,
                color,
                width,
                radius,
            })?;
        }
        Ok(())
    }

    pub fn overlay(&mut self, rect: Rect, color: Rgb565, alpha: u8) -> Result<(), BuildError> {
        let clip = self.current_clip();
        let g = self.to_global(rect).intersect(clip);
        if alpha != 0 && !g.is_empty() {
            self.commands.push(PaintCmd::Overlay {
                rect: g,
                clip,
                color,
                alpha: alpha.min(15),
            })?;
        }
        Ok(())
    }

    /// Paint a semi-transparent rounded-rectangle tint in widget-local coordinates.
    pub fn rounded_overlay(
        &mut self,
        rect: Rect,
        radius: u8,
        color: Rgb565,
        alpha: u8,
    ) -> Result<(), BuildError> {
        if radius == 0 {
            return self.overlay(rect, color, alpha);
        }
        let a = alpha.min(15);
        if a == 0 {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(rect);
        if g.intersect(clip).is_empty() {
            return Ok(());
        }
        #[cfg(feature = "surfaces")]
        {
            self.commands.push(PaintCmd::SmoothRoundedRect {
                rect: g,
                clip,
                fill: Some(color),
                border_color: None,
                radii: [radius; 4],
                border_width: 0,
                smooth: false,
                alpha: a,
            })
        }
        #[cfg(not(feature = "surfaces"))]
        {
            self.commands.push(PaintCmd::RoundedOverlay {
                rect: g,
                clip,
                color,
                alpha: a,
                radius,
            })
        }
    }

    /// Paint a semi-transparent state tint matching the widget's exact [`crate::composition::BodySilhouette`].
    pub fn body_overlay(&mut self, color: Rgb565, alpha: u8) -> Result<(), BuildError> {
        let a = alpha.min(15);
        if a == 0 {
            return Ok(());
        }
        let sil = self.body_silhouette();
        let clip = self.current_clip();
        let g = self.to_global(sil.bounds);
        emit_silhouette_overlay(&mut self.commands, sil, g, clip, color, a)
    }

    /// Invert underlying RGB565/1-bit pixels inside the widget's [`crate::composition::BodySilhouette`] inset by `(inset_x, inset_y)`.
    pub fn body_invert(&mut self, inset_x: u32, inset_y: u32) -> Result<(), BuildError> {
        let sil = self.body_silhouette().inset_xy(inset_x, inset_y);
        let clip = self.current_clip();
        let g = self.to_global(sil.bounds);
        emit_silhouette_overlay(
            &mut self.commands,
            sil,
            g,
            clip,
            Rgb565::new(31, 63, 31),
            INVERT_ALPHA,
        )
    }

    /// Invert underlying RGB565/1-bit pixels inside `rect` in widget-local coordinates (`*px ^= 0xFFFF`).
    pub fn invert_rect(&mut self, rect: Rect) -> Result<(), BuildError> {
        let clip = self.current_clip();
        let g = self.to_global(rect).intersect(clip);
        if !g.is_empty() {
            self.commands.push(PaintCmd::Overlay {
                rect: g,
                clip,
                color: Rgb565::new(31, 63, 31),
                alpha: INVERT_ALPHA,
            })?;
        }
        Ok(())
    }

    /// Invert underlying RGB565/1-bit pixels inside rounded `rect` in widget-local coordinates.
    pub fn invert_rounded_rect(&mut self, rect: Rect, radius: u8) -> Result<(), BuildError> {
        if radius == 0 {
            return self.invert_rect(rect);
        }
        let clip = self.current_clip();
        let g = self.to_global(rect);
        if !g.intersect(clip).is_empty() {
            self.commands.push(PaintCmd::RoundedOverlay {
                rect: g,
                clip,
                color: Rgb565::new(31, 63, 31),
                alpha: INVERT_ALPHA,
                radius,
            })?;
        }
        Ok(())
    }

    pub fn icon(&mut self, rect: Rect, kind: IconKind, color: Rgb565) -> Result<(), BuildError> {
        if kind == IconKind::None {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(rect);
        if !g.intersect(clip).is_empty() {
            self.commands.push(PaintCmd::Icon {
                rect: g,
                clip,
                kind,
                color,
            })?;
        }
        Ok(())
    }

    pub fn shadow(
        &mut self,
        rect: Rect,
        radius: u8,
        shadow: crate::effects::Shadow,
    ) -> Result<(), BuildError> {
        if shadow.alpha() == 0 {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(rect);
        if !g.is_empty() && shadow.bounds(g).intersects(clip) {
            self.commands.push(PaintCmd::Shadow {
                rect: g,
                clip,
                shadow,
                projection: crate::effects::Projection(0),
                radius: radius.into(),
            })?;
        }
        Ok(())
    }

    /// Borrow the retained sample slice for a mounted `Sparkline` or sample-routed `Custom` node (`props.series`).
    #[inline]
    pub fn sparkline_samples(&self, series: u8) -> &'a [i16] {
        self.ctx.tree.sparklines.slice(series)
    }

    /// Draw a connected polyline inside widget-local `rect`, mapping `[min, max]` vertically.
    ///
    /// When `samples` borrows this node's retained sparkline slot (`props.series`), emits a
    /// [`PaintCmd::Sparkline`] so incremental `Output::samples` updates repaint without rebuilding
    /// commands. Otherwise emits line segments directly.
    pub fn polyline(
        &mut self,
        rect: Rect,
        samples: &[i16],
        min: i16,
        max: i16,
        color: Rgb565,
    ) -> Result<(), BuildError> {
        let g = self.to_global(rect);
        let clip = self.current_clip();
        if g.intersect(clip).is_empty() {
            return Ok(());
        }
        let stroke = self.ctx.part.sparkline_width().unwrap_or(1).max(1);
        if crate::capacity::MAX_SPARKLINES > 0 {
            let series = self.ctx.node.props.series;
            if usize::from(series) < crate::capacity::MAX_SPARKLINES {
                let slot = self.ctx.tree.sparklines.slice(series);
                if core::ptr::eq(samples.as_ptr(), slot.as_ptr()) && samples.len() == slot.len() {
                    return self.commands.push(PaintCmd::Sparkline {
                        rect: g,
                        clip,
                        color,
                        series,
                        min,
                        max,
                        stroke_width: stroke,
                    });
                }
            }
        }
        if samples.is_empty() {
            return Ok(());
        }
        let n = samples.len();
        let point = |idx: usize, sample: i16| -> Point {
            let w_span = rect.w.saturating_sub(1);
            let h_span = rect.h.saturating_sub(1);
            let x = if n <= 1 || w_span == 0 {
                rect.x.saturating_add((w_span / 2) as i32)
            } else {
                let num = (idx.min(n - 1) as u64).saturating_mul(u64::from(w_span));
                let den = (n - 1) as u64;
                rect.x.saturating_add((num / den) as i32)
            };
            let y = if h_span == 0 {
                rect.y
            } else if min >= max {
                rect.y + (h_span / 2) as i32
            } else {
                let h_clamped = h_span.min(u16::MAX as u32);
                let span = max.abs_diff(min) as u32;
                let clamped = sample.clamp(min, max);
                let diff = max.abs_diff(clamped) as u32;
                let num = diff * h_clamped + span / 2;
                rect.y + (num / span) as i32
            };
            Point::new(x, y)
        };
        if n == 1 {
            let p = point(0, samples[0]);
            return self.fill(Rect::new(p.x, p.y, 1, 1), color);
        }
        let mut prev = point(0, samples[0]);
        for (i, &val) in samples.iter().enumerate().skip(1) {
            let next = point(i, val);
            self.line(prev, next, color, stroke, false)?;
            prev = next;
        }
        Ok(())
    }

    pub fn line(
        &mut self,
        p0: Point,
        p1: Point,
        color: Rgb565,
        width: u8,
        aa: bool,
    ) -> Result<(), BuildError> {
        self.line_alpha(p0, p1, color, width, aa, 15)
    }

    pub fn line_alpha(
        &mut self,
        p0: Point,
        p1: Point,
        color: Rgb565,
        width: u8,
        aa: bool,
        alpha: u8,
    ) -> Result<(), BuildError> {
        let alpha = alpha.min(15);
        if width == 0 || alpha == 0 {
            return Ok(());
        }
        let cmd = PaintCmd::Line {
            p0: self.point_global(p0),
            p1: self.point_global(p1),
            clip: self.current_clip(),
            color,
            width,
            aa,
            alpha,
        };
        if !cmd.bounds().is_empty() {
            self.commands.push(cmd)?;
        }
        Ok(())
    }

    /// Submit a prepared flash-resident outline as a single command.
    pub fn static_path(
        &mut self,
        rect: Rect,
        path: &'static crate::path::Path<'static>,
        paint: crate::path::PathPaint,
        color: Rgb565,
    ) -> Result<(), BuildError> {
        self.static_path_alpha(rect, path, paint, color, 15)
    }

    pub fn static_path_alpha(
        &mut self,
        rect: Rect,
        path: &'static crate::path::Path<'static>,
        paint: crate::path::PathPaint,
        color: Rgb565,
        alpha: u8,
    ) -> Result<(), BuildError> {
        let alpha = alpha.min(15);
        if alpha == 0 {
            return Ok(());
        }
        let rect = self.to_global(rect);
        let clip = self.current_clip();
        if !path.edges.is_empty() && rect.intersects(clip) {
            self.commands.push(PaintCmd::StaticPath {
                path,
                rect,
                clip,
                paint,
                color,
                alpha,
            })?
        }
        Ok(())
    }
    /// Snapshot a runtime-generated outline into the bounded command list.
    pub fn path(
        &mut self,
        rect: Rect,
        path: crate::path::Path<'_>,
        paint: crate::path::PathPaint,
        color: Rgb565,
    ) -> Result<(), BuildError> {
        self.path_alpha(rect, path, paint, color, 15)
    }

    pub fn path_alpha(
        &mut self,
        rect: Rect,
        path: crate::path::Path<'_>,
        paint: crate::path::PathPaint,
        color: Rgb565,
        alpha: u8,
    ) -> Result<(), BuildError> {
        let alpha = alpha.min(15);
        if alpha == 0 {
            return Ok(());
        }
        let rect = self.to_global(rect);
        let clip = self.current_clip();
        if path.edges.is_empty() || !rect.intersects(clip) {
            return Ok(());
        }
        let chunks = path.edges.len().div_ceil(4);
        if chunks >= MAX_COMMANDS - self.commands.count() {
            return Err(BuildError::Commands);
        }
        self.commands.push(PaintCmd::PathRun {
            rect,
            clip,
            paint,
            color,
            chunks: chunks as u16,
            alpha,
        })?;
        for slice in path.edges.chunks(4) {
            let mut edges = [crate::path::PathEdge::EMPTY; 4];
            edges[..slice.len()].copy_from_slice(slice);
            self.commands.push(PaintCmd::PathEdges {
                len: slice.len() as u8,
                edges,
            })?;
        }
        Ok(())
    }
    pub fn circle(
        &mut self,
        center: Point,
        radius: u16,
        fill: Option<Rgb565>,
        border_color: Option<Rgb565>,
        border_width: u8,
    ) -> Result<(), BuildError> {
        self.circle_alpha(center, radius, fill, border_color, border_width, 15)
    }

    pub fn circle_alpha(
        &mut self,
        center: Point,
        radius: u16,
        fill: Option<Rgb565>,
        border_color: Option<Rgb565>,
        border_width: u8,
        alpha: u8,
    ) -> Result<(), BuildError> {
        let alpha = alpha.min(15);
        if alpha == 0 || (fill.is_none() && (border_color.is_none() || border_width == 0)) {
            return Ok(());
        }
        let cmd = PaintCmd::Circle {
            center: self.point_global(center),
            clip: self.current_clip(),
            radius,
            fill,
            border_color,
            border_width,
            alpha,
        };
        if !cmd.bounds().is_empty() {
            self.commands.push(cmd)?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn arc(
        &mut self,
        center: Point,
        radius: u16,
        start_deg: i16,
        sweep_deg: i16,
        width: u8,
        cap_round: bool,
        color: Rgb565,
    ) -> Result<(), BuildError> {
        self.arc_alpha(
            center, radius, start_deg, sweep_deg, width, cap_round, color, 15,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn arc_alpha(
        &mut self,
        center: Point,
        radius: u16,
        start_deg: i16,
        sweep_deg: i16,
        width: u8,
        cap_round: bool,
        color: Rgb565,
        alpha: u8,
    ) -> Result<(), BuildError> {
        let alpha = alpha.min(15);
        if width == 0 || sweep_deg == 0 || alpha == 0 {
            return Ok(());
        }
        let cmd = PaintCmd::Arc {
            center: self.point_global(center),
            clip: self.current_clip(),
            radius,
            start_deg,
            sweep_deg,
            color,
            width,
            cap_round,
            edge_width: 0,
            alpha,
        };
        if !cmd.bounds().is_empty() {
            self.commands.push(cmd)?;
        }
        Ok(())
    }

    /// Draw the node's own text (`props.text`) inside a widget-local `rect`.
    pub fn node_text(
        &mut self,
        rect: Rect,
        props: &StoredProps,
        color: Rgb565,
        align: TextAlign,
    ) -> Result<(), BuildError> {
        if matches!(props.text(), crate::view::TextRef::Static("")) {
            return Ok(());
        }
        let clip = self.current_clip();
        let g = self.to_global(rect);
        let eff_clip = g.intersect(clip);
        if eff_clip.is_empty() {
            return Ok(());
        }
        let ellipsis = props.ellipsis();
        let mut font = self.ctx.text.resolved_font(props.fit_font(), props.font());
        let mut eff_max_lines = crate::layout::resolve_effective_max_lines(
            props.max_lines,
            ellipsis,
            g.h,
            self.line_height(font),
            props.line_spacing,
        );
        if !self.ctx.text.valid()
            && props.fit_font()
            && let Some(m) = self.ctx.measurer
        {
            font = crate::layout::resolve_fitted_font(
                props.font(),
                true,
                self.node_text_str(),
                g.w,
                eff_max_lines,
                props.letter_spacing,
                props.line_spacing,
                m,
            );
            eff_max_lines = crate::layout::resolve_effective_max_lines(
                props.max_lines,
                ellipsis,
                g.h,
                self.line_height(font),
                props.line_spacing,
            );
        }
        self.commands.push(PaintCmd::text_full(
            Point::new(g.x, g.y),
            eff_clip,
            TextId(self.slot),
            color,
            g.w,
            eff_max_lines,
            ellipsis,
            font,
            align,
            props.text_style(),
            props.letter_spacing,
            props.line_spacing,
        ))
    }

    #[inline]
    fn measure_single_line_px(&self, font: FontId, s: &str) -> u32 {
        if s.is_empty() {
            return 0;
        }
        self.measure_spec(
            s,
            crate::layout::TextMeasureSpec::new(font, u32::MAX / 4)
                .max_lines(1)
                .wrap(WrapMode::None),
        )
        .size
        .width
    }

    fn emit_inline_chunks(
        &mut self,
        start_x: i32,
        y: i32,
        clip: Rect,
        s: &str,
        color: Rgb565,
        font: FontId,
    ) -> Result<u32, BuildError> {
        let mut off = 0usize;
        let mut x_off = 0i32;
        while off < s.len() {
            let mut end = off;
            for (rel_idx, ch) in s[off..].char_indices() {
                let next_end = rel_idx + ch.len_utf8();
                if next_end <= 12 {
                    end = off + next_end;
                } else {
                    break;
                }
            }
            if end == off {
                break;
            }
            if let Some(cmd) = PaintCmd::inline_text_ellipsis(
                Point::new(start_x.saturating_add(x_off), y),
                clip,
                &s[off..end],
                color,
                u16::MAX,
                font,
                TextAlign::Start,
                EllipsisMode::None,
            ) {
                self.commands.push(cmd.with_resolved_inline_align(true))?;
            }
            off = end;
            if off < s.len() {
                x_off = self.measure_single_line_px(font, &s[..off]) as i32;
            }
        }
        Ok(self.measure_single_line_px(font, s))
    }

    fn fit_prefix_end_by_width(&self, font: FontId, s: &str, budget: u32) -> usize {
        if budget == 0 || s.is_empty() {
            return 0;
        }
        let mut lo = 0usize;
        let mut hi = s.len();
        let mut best = 0usize;
        // Binary search over byte index, snapping mid to char boundary.
        while lo <= hi {
            let mut mid = (lo + hi) / 2;
            while mid > lo && !s.is_char_boundary(mid) {
                mid -= 1;
            }
            if mid < lo {
                mid = lo;
            }
            let w = self.measure_single_line_px(font, &s[..mid]);
            if w <= budget {
                best = mid;
                if mid >= s.len() {
                    break;
                }
                let step = s[mid..].chars().next().map_or(1, char::len_utf8);
                lo = mid + step;
            } else if mid == 0 {
                break;
            } else {
                let step = s[..mid].chars().next_back().map_or(1, char::len_utf8);
                if mid <= lo {
                    break;
                }
                hi = mid - step;
            }
        }
        let mut trimmed = s[..best].trim_end_matches([' ', '\t']).len();
        while trimmed > 0 && !s.is_char_boundary(trimmed) {
            trimmed -= 1;
        }
        trimmed
    }

    fn fit_suffix_start_by_width(&self, font: FontId, s: &str, budget: u32) -> usize {
        if budget == 0 || s.is_empty() {
            return s.len();
        }
        let mut lo = 0usize;
        let mut hi = s.len();
        let mut best = s.len();
        while lo <= hi {
            let mut mid = (lo + hi) / 2;
            while mid < hi && !s.is_char_boundary(mid) {
                mid += 1;
            }
            let w = self.measure_single_line_px(font, &s[mid..]);
            if w <= budget {
                best = mid;
                if mid == 0 || mid <= lo {
                    break;
                }
                let step = s[..mid].chars().next_back().map_or(1, char::len_utf8);
                hi = mid - step;
            } else if mid >= s.len() || mid >= hi {
                break;
            } else {
                let step = s[mid..].chars().next().map_or(1, char::len_utf8);
                lo = mid + step;
            }
        }
        let trimmed = s[best..].trim_start_matches([' ', '\t']);
        s.len() - trimmed.len()
    }

    /// Center a single line vertically, allowing its actual ink (including
    /// descenders and fallback glyphs) to occupy the full content rectangle.
    pub fn centered_text(
        &mut self,
        rect: Rect,
        text: &str,
        color: Rgb565,
        font: FontId,
    ) -> Result<(), BuildError> {
        self.aligned_text_ellipsis(
            rect,
            text,
            color,
            font,
            TextAlign::Center,
            EllipsisMode::None,
        )
    }

    /// Align a single line horizontally and keep its visible ink vertically inside
    /// the content rectangle, including descenders and font fallback overhang.
    pub fn aligned_text_ellipsis(
        &mut self,
        rect: Rect,
        text: &str,
        color: Rgb565,
        font: FontId,
        align: TextAlign,
        ellipsis: EllipsisMode,
    ) -> Result<(), BuildError> {
        let ink = self
            .measure_spec(
                text,
                crate::layout::TextMeasureSpec::new(font, rect.w)
                    .max_lines(1)
                    .wrap(WrapMode::None)
                    .ellipsis(ellipsis),
            )
            .ink;
        let nominal =
            i64::from(rect.y) + (i64::from(rect.h) - i64::from(self.line_height(font))) / 2;
        let top = i64::from(rect.y) - i64::from(ink.y);
        let bottom = rect.bottom64() - ink.bottom64();
        let origin_y = nominal
            .clamp(top, bottom.max(top))
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        self.text_in_clip(rect, origin_y, text, color, font, align, ellipsis)
    }

    /// Draw single-line UTF-8 text (arbitrary length) inside widget-local `rect` without ellipsis.
    pub fn text(
        &mut self,
        rect: Rect,
        text: &str,
        color: Rgb565,
        font: FontId,
        align: TextAlign,
    ) -> Result<(), BuildError> {
        self.text_ellipsis(rect, text, color, font, align, EllipsisMode::None)
    }

    /// Draw single-line UTF-8 text (arbitrary length) inside widget-local `rect` with [`EllipsisMode`].
    pub fn text_ellipsis(
        &mut self,
        rect: Rect,
        text: &str,
        color: Rgb565,
        font: FontId,
        align: TextAlign,
        ellipsis: EllipsisMode,
    ) -> Result<(), BuildError> {
        self.text_in_clip(rect, rect.y, text, color, font, align, ellipsis)
    }

    #[allow(clippy::too_many_arguments)]
    fn text_in_clip(
        &mut self,
        rect: Rect,
        origin_y: i32,
        text: &str,
        color: Rgb565,
        font: FontId,
        align: TextAlign,
        ellipsis: EllipsisMode,
    ) -> Result<(), BuildError> {
        let mut g = self.to_global(rect);
        let eff_clip = g.intersect(self.current_clip());
        g.y = self.bounds.y.saturating_add(origin_y);
        let line = text.split(['\r', '\n']).next().unwrap_or("");
        if eff_clip.is_empty() || g.w == 0 || line.is_empty() {
            return Ok(());
        }
        let eff_align = if self.ctx.node.props.is_rtl() {
            match align {
                TextAlign::Start => TextAlign::End,
                TextAlign::End => TextAlign::Start,
                TextAlign::Center => TextAlign::Center,
            }
        } else {
            align
        };
        let wrap_w = g.w.min(u16::MAX as u32) as u16;
        if line.len() <= 12 {
            if let Some(cmd) = PaintCmd::inline_text_ellipsis(
                Point::new(g.x, g.y),
                eff_clip,
                line,
                color,
                wrap_w,
                font,
                eff_align,
                ellipsis,
            ) {
                self.commands
                    .push(cmd.with_resolved_inline_align(self.ctx.node.props.is_rtl()))?;
            }
            return Ok(());
        }

        #[cfg(feature = "shaped-inline")]
        if self.ctx.measurer.is_some_and(|m| m.shapes_full_runs()) {
            let packed = PaintCmd::pack_inline_style(
                eff_align,
                ellipsis,
                TextGamma::Linear,
                SubpixelOrder::None,
            ) | (u8::from(self.ctx.node.props.is_rtl()) << 7);
            return self.commands.push_text_run(
                Point::new(g.x, g.y),
                eff_clip,
                line,
                color,
                wrap_w,
                font,
                packed,
            );
        }
        let full_w = self.measure_single_line_px(font, line);
        let vis_w = if ellipsis.is_enabled() && full_w > g.w {
            self.measure_spec(
                line,
                crate::layout::TextMeasureSpec::new(font, g.w)
                    .max_lines(1)
                    .ellipsis(ellipsis)
                    .wrap(WrapMode::None),
            )
            .size
            .width
        } else {
            full_w.min(g.w)
        };
        let start_x = g.x
            + match eff_align {
                TextAlign::Start => 0,
                TextAlign::Center => (g.w.saturating_sub(vis_w) / 2) as i32,
                TextAlign::End => g.w.saturating_sub(vis_w) as i32,
            };

        if !ellipsis.is_enabled() || full_w <= g.w {
            let _ = self.emit_inline_chunks(start_x, g.y, eff_clip, line, color, font)?;
            return Ok(());
        }

        let probe_ell = self.measure_single_line_px(font, "a\u{2026}");
        let probe_auto = self
            .measure_spec(
                "a\nb",
                crate::layout::TextMeasureSpec::new(font, 4096)
                    .max_lines(1)
                    .ellipsis(EllipsisMode::End)
                    .wrap(WrapMode::None),
            )
            .size
            .width;
        let ell_str = if probe_ell == probe_auto {
            "\u{2026}"
        } else {
            let dot_w = self.measure_single_line_px(font, ".");
            if dot_w.saturating_mul(3) <= g.w {
                "..."
            } else if dot_w.saturating_mul(2) <= g.w {
                ".."
            } else {
                "."
            }
        };
        let ell_w = self.measure_single_line_px(font, ell_str);
        if ell_w == 0 || ell_w > g.w {
            return Ok(());
        }
        let budget = g.w.saturating_sub(ell_w);
        let emit_combined = |canvas: &mut Self,
                             prefix: &str,
                             ell: &str,
                             suffix: &str|
         -> Result<bool, BuildError> {
            let total = prefix.len() + ell.len() + suffix.len();
            if total > 192 {
                return Ok(false);
            }
            let mut buf = [0u8; 192];
            buf[..prefix.len()].copy_from_slice(prefix.as_bytes());
            let mid = prefix.len() + ell.len();
            buf[prefix.len()..mid].copy_from_slice(ell.as_bytes());
            buf[mid..total].copy_from_slice(suffix.as_bytes());
            if let Ok(combined) = core::str::from_utf8(&buf[..total]) {
                let _ = canvas.emit_inline_chunks(start_x, g.y, eff_clip, combined, color, font)?;
                return Ok(true);
            }
            Ok(false)
        };
        match ellipsis {
            EllipsisMode::None => {
                let _ = self.emit_inline_chunks(start_x, g.y, eff_clip, line, color, font)?;
            }
            EllipsisMode::End => {
                let pe = self.fit_prefix_end_by_width(font, line, budget);
                if !emit_combined(self, &line[..pe], ell_str, "")? {
                    let pre_w =
                        self.emit_inline_chunks(start_x, g.y, eff_clip, &line[..pe], color, font)?;
                    if let Some(cmd) = PaintCmd::inline_text_ellipsis(
                        Point::new(start_x.saturating_add(pre_w as i32), g.y),
                        eff_clip,
                        ell_str,
                        color,
                        u16::MAX,
                        font,
                        TextAlign::Start,
                        EllipsisMode::None,
                    ) {
                        self.commands.push(cmd.with_resolved_inline_align(true))?;
                    }
                }
            }
            EllipsisMode::Start => {
                let ss = self.fit_suffix_start_by_width(font, line, budget);
                if !emit_combined(self, "", ell_str, &line[ss..])? {
                    if let Some(cmd) = PaintCmd::inline_text_ellipsis(
                        Point::new(start_x, g.y),
                        eff_clip,
                        ell_str,
                        color,
                        u16::MAX,
                        font,
                        TextAlign::Start,
                        EllipsisMode::None,
                    ) {
                        self.commands.push(cmd.with_resolved_inline_align(true))?;
                    }
                    let _ = self.emit_inline_chunks(
                        start_x.saturating_add(ell_w as i32),
                        g.y,
                        eff_clip,
                        &line[ss..],
                        color,
                        font,
                    )?;
                }
            }
            EllipsisMode::Middle => {
                let pe = self.fit_prefix_end_by_width(font, line, budget.div_ceil(2));
                let pre_slice_w = self.measure_single_line_px(font, &line[..pe]);
                let rem_budget = g.w.saturating_sub(pre_slice_w.saturating_add(ell_w));
                let rel_ss = self.fit_suffix_start_by_width(font, &line[pe..], rem_budget);
                if !emit_combined(self, &line[..pe], ell_str, &line[pe + rel_ss..])? {
                    let pre_w =
                        self.emit_inline_chunks(start_x, g.y, eff_clip, &line[..pe], color, font)?;
                    let ell_x = start_x.saturating_add(pre_w as i32);
                    if let Some(cmd) = PaintCmd::inline_text_ellipsis(
                        Point::new(ell_x, g.y),
                        eff_clip,
                        ell_str,
                        color,
                        u16::MAX,
                        font,
                        TextAlign::Start,
                        EllipsisMode::None,
                    ) {
                        self.commands.push(cmd.with_resolved_inline_align(true))?;
                    }
                    let _ = self.emit_inline_chunks(
                        ell_x.saturating_add(ell_w as i32),
                        g.y,
                        eff_clip,
                        &line[pe + rel_ss..],
                        color,
                        font,
                    )?;
                }
            }
        }
        Ok(())
    }

    /// Paint the full default appearance of the current built-in node (valid inside `paint_override`).
    pub fn paint_default(&mut self) -> Result<(), BuildError> {
        paint_builtin_node(&self.ctx, &mut self.commands)
    }

    pub fn paint_box_bg(&mut self) -> Result<(), BuildError> {
        let ctx = &self.ctx;
        emit_box_bg_and_border(ctx, &mut self.commands)
    }

    /// Current widget-local bounds of the native slider thumb, including its
    /// animation, part styling, and writing direction. Available to paint overrides.
    pub fn slider_thumb_rect(&self) -> Option<Rect> {
        (self.ctx.node.kind == NodeKind::Slider).then(|| slider_parts_geometry(&self.ctx).1)
    }

    pub fn paint_slider_track(&mut self) -> Result<(), BuildError> {
        let ctx = &self.ctx;
        if crate::capacity::has_kind(NodeKind::Slider) && ctx.node.kind == NodeKind::Slider {
            paint_slider_parts(ctx, true, false, &mut self.commands)?;
        }
        Ok(())
    }

    pub fn paint_slider_knob(&mut self) -> Result<(), BuildError> {
        let ctx = &self.ctx;
        if crate::capacity::has_kind(NodeKind::Slider) && ctx.node.kind == NodeKind::Slider {
            paint_slider_parts(ctx, false, true, &mut self.commands)?;
        }
        Ok(())
    }

    pub fn paint_toggle_track(&mut self) -> Result<(), BuildError> {
        let ctx = &self.ctx;
        if crate::capacity::has_kind(NodeKind::Toggle) && ctx.node.kind == NodeKind::Toggle {
            paint_toggle_parts(ctx, true, false, &mut self.commands)?;
        }
        Ok(())
    }

    pub fn paint_toggle_knob(&mut self) -> Result<(), BuildError> {
        let ctx = &self.ctx;
        if crate::capacity::has_kind(NodeKind::Toggle) && ctx.node.kind == NodeKind::Toggle {
            paint_toggle_parts(ctx, false, true, &mut self.commands)?;
        }
        Ok(())
    }

    pub fn paint_progress_bar(&mut self) -> Result<(), BuildError> {
        let ctx = &self.ctx;
        if crate::capacity::has_kind(NodeKind::ProgressBar)
            && ctx.node.kind == NodeKind::ProgressBar
        {
            paint_progress_bar_node(ctx, &mut self.commands)?;
        }
        Ok(())
    }

    pub fn measure_text(&self, font: FontId, s: &str, max_w: u32) -> Size {
        if let Some(m) = self.ctx.measurer {
            m.measure(s, crate::layout::TextMeasureSpec::new(font, max_w))
                .size
        } else {
            Size::new((s.chars().count() as u32).saturating_mul(8).min(max_w), 16)
        }
    }

    /// Single-line advance and ink bearings measured from the physical left
    /// of the run, independent of script and containing layout direction.
    pub fn measure_line(&self, font: FontId, text: &str) -> crate::layout::TextMeasureOut {
        let spec = crate::layout::TextMeasureSpec::new(font, u32::from(u16::MAX))
            .max_lines(1)
            .wrap(WrapMode::None);
        if let Some(m) = self.ctx.measurer {
            m.measure_with_resolved_align(text, spec, true)
        } else {
            self.measure_spec(text, spec)
        }
    }

    pub fn measure_spec(
        &self,
        s: &str,
        spec: crate::layout::TextMeasureSpec,
    ) -> crate::layout::TextMeasureOut {
        if let Some(m) = self.ctx.measurer {
            m.measure(s, spec)
        } else {
            let w = (s.chars().count() as u32)
                .saturating_mul(8)
                .min(spec.max_width);
            crate::layout::TextMeasureOut {
                size: Size::new(w, 16),
                ink: Rect::new(0, 0, w, 16),
                lines: u16::from(!s.is_empty()),
                cacheable: true,
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn measure_text_full(
        &self,
        font: FontId,
        s: &str,
        max_w: u32,
        max_lines: u8,
        ellipsis: EllipsisMode,
        align: TextAlign,
        wrap: WrapMode,
        letter_spacing: i8,
        line_spacing: i8,
    ) -> crate::layout::TextMeasureOut {
        self.measure_spec(
            s,
            crate::layout::TextMeasureSpec::new(font, max_w)
                .max_lines(max_lines)
                .ellipsis(ellipsis)
                .align(align)
                .wrap(wrap)
                .letter_spacing(letter_spacing)
                .line_spacing(line_spacing),
        )
    }

    #[inline]
    pub fn is_hovered(&self) -> bool {
        self.ctx.is_hovered()
    }

    #[inline]
    pub fn is_focused(&self) -> bool {
        self.ctx.state.focused
    }

    /// Whether the widget owns input focus, including pointer focus with a hidden focus ring.
    pub fn has_input_focus(&self) -> bool {
        self.ctx.focus.focused_slot == Some(self.slot)
    }

    pub fn line_height(&self, font: FontId) -> u32 {
        self.ctx.measurer.map_or(16, |m| m.line_height(font).max(1))
    }

    pub fn ascent(&self, font: FontId) -> u16 {
        self.ctx.measurer.map_or(12, |m| m.ascent(font))
    }

    /// Borrow the text stored on this widget node (`props.text()`).
    pub fn node_text_str(&self) -> &'a str {
        #[cfg(all(feature = "output-routing", liuli_output_widget))]
        if let CmdSink::Behavior(capture) = &self.commands
            && let Some(text) = capture.text
        {
            return text;
        }
        self.ctx.tree.text_str(self.ctx.node.props.text())
    }

    /// Draw a zero-copy byte slice of this node's own stored text (`props.text()`).
    #[allow(clippy::too_many_arguments)]
    pub fn line_text(
        &mut self,
        local_pos: Point,
        byte_start: u16,
        byte_len: u16,
        font: FontId,
        color: Rgb565,
        max_width: u32,
        align: TextAlign,
    ) -> Result<(), BuildError> {
        self.line_text_styled(
            local_pos,
            byte_start,
            byte_len,
            font,
            color,
            max_width,
            align,
            EllipsisMode::None,
            TextStyleFlags::DEFAULT,
            0,
        )
    }

    /// Draw a zero-copy byte slice of this node's own stored text with truncation and style flags.
    #[allow(clippy::too_many_arguments)]
    pub fn line_text_styled(
        &mut self,
        local_pos: Point,
        byte_start: u16,
        byte_len: u16,
        font: FontId,
        color: Rgb565,
        max_width: u32,
        align: TextAlign,
        ellipsis: EllipsisMode,
        style: TextStyleFlags,
        letter_spacing: i8,
    ) -> Result<(), BuildError> {
        let g = Point::new(self.bounds.x + local_pos.x, self.bounds.y + local_pos.y);
        let cur_clip = self.current_clip();
        let lh = self.line_height(font) as i32;
        let v_band = Rect::new(
            cur_clip.x,
            g.y.saturating_sub(4),
            cur_clip.w,
            u32::try_from(lh.saturating_add(8).max(1)).unwrap_or(u32::MAX),
        );
        let clip = cur_clip.intersect(v_band);
        if clip.is_empty() || max_width == 0 || byte_len == 0 {
            return Ok(());
        }
        self.commands.push(PaintCmd::SubText {
            font,
            align,
            ellipsis,
            text: TextId(self.slot),
            start: byte_start,
            len: byte_len,
            color,
            wrap_width: max_width.min(u16::MAX as u32) as u16,
            style,
            letter_spacing,
            pos: g,
            clip,
        })
    }

    /// Temporarily expand the canvas clip to the node's ink bounds (`unbounded_clip` / `paint_overflow`).
    pub fn with_unbounded_clip<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let expanded = self.ctx.node.visible_rect.intersect(self.ctx.screen);
        let depth = usize::from(self.clip_depth);
        if depth >= MAX_CLIP_DEPTH {
            let prev = self.clip_stack[depth - 1];
            self.clip_stack[depth - 1] = expanded;
            let res = f(self);
            self.clip_stack[depth - 1] = prev;
            return res;
        }
        self.clip_stack[depth] = expanded;
        self.clip_depth += 1;
        let res = f(self);
        self.clip_depth -= 1;
        res
    }

    /// Current progress (`0..=1000`) for one state channel on this node.
    pub fn state_progress(&self, state: crate::view::MotionState) -> i32 {
        self.ctx
            .node
            .state_progress_for(state, self.state.focused, self.ctx.anims, || {
                self.ctx
                    .tree
                    .candidate_range(self.slot as usize, &self.ctx.node.props)
            })
    }

    /// Raw animation progress for one state channel without clamping `0..=1000`
    /// (preserving underdamped spring overshoot).
    pub fn state_progress_unclamped(&self, state: crate::view::MotionState) -> i32 {
        self.ctx.node.state_progress_unclamped_for(
            state,
            self.state.focused,
            self.ctx.anims,
            || {
                self.ctx
                    .tree
                    .candidate_range(self.slot as usize, &self.ctx.node.props)
            },
        )
    }

    /// Widget-local cursor hover point relative to this node's layout origin (`interactions` feature).
    #[inline]
    pub const fn hover_origin(&self) -> Option<Point> {
        self.state.hover_origin()
    }
}

pub fn emit_commands(
    tree: &RetainedTree,
    anims: &AnimPool,
    focus: PaintFocusInfo,
    screen: Rect,
    out: &mut CommandList,
) -> Result<(), BuildError> {
    emit_commands_with(tree, anims, focus, screen, out, |_, _, _| Ok(()))
}

pub fn emit_commands_with(
    tree: &RetainedTree,
    anims: &AnimPool,
    focus: PaintFocusInfo,
    screen: Rect,
    out: &mut CommandList,
    custom: impl FnMut(Key, &StoredProps, &mut WidgetCanvas<'_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    emit_commands_with_override(tree, anims, focus, screen, out, custom, |_, _, _, _, _| {
        Ok(PaintOverride::Default)
    })
}

pub fn emit_commands_with_override(
    tree: &RetainedTree,
    anims: &AnimPool,
    focus: PaintFocusInfo,
    screen: Rect,
    out: &mut CommandList,
    custom: impl FnMut(Key, &StoredProps, &mut WidgetCanvas<'_>) -> Result<(), BuildError>,
    override_cb: impl FnMut(
        Key,
        NodeKind,
        &StoredProps,
        PaintState,
        &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError>,
) -> Result<(), BuildError> {
    emit_commands_with_measurer(tree, anims, focus, screen, None, out, custom, override_cb)
}

#[cfg(not(feature = "layers"))]
#[allow(clippy::too_many_arguments)]
pub fn preflight_commands_with_measurer(
    tree: &RetainedTree,
    anims: &AnimPool,
    focus: PaintFocusInfo,
    screen: Rect,
    measurer: Option<&dyn crate::layout::TextMeasurer>,
    custom: impl FnMut(Key, &StoredProps, &mut WidgetCanvas<'_>) -> Result<(), BuildError>,
    override_cb: impl FnMut(
        Key,
        NodeKind,
        &StoredProps,
        PaintState,
        &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError>,
) -> Result<usize, (Option<Key>, BuildError)> {
    emit_or_preflight_commands_with_measurer(
        tree,
        anims,
        focus,
        screen,
        measurer,
        None,
        custom,
        override_cb,
    )
}

#[cfg(not(feature = "layers"))]
#[allow(clippy::too_many_arguments)]
pub fn emit_or_preflight_commands_with_measurer(
    tree: &RetainedTree,
    anims: &AnimPool,
    focus: PaintFocusInfo,
    screen: Rect,
    measurer: Option<&dyn crate::layout::TextMeasurer>,
    out: Option<&mut CommandList>,
    custom: impl FnMut(Key, &StoredProps, &mut WidgetCanvas<'_>) -> Result<(), BuildError>,
    override_cb: impl FnMut(
        Key,
        NodeKind,
        &StoredProps,
        PaintState,
        &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError>,
) -> Result<usize, (Option<Key>, BuildError)> {
    let mut preflight = PreflightState::ZERO;
    let mut sink = match out {
        Some(list) => CmdSink::Write(list),
        None => CmdSink::Preflight(&mut preflight),
    };
    match emit_commands_inner(
        tree,
        anims,
        focus,
        screen,
        measurer,
        &mut sink,
        custom,
        override_cb,
    ) {
        Ok(()) => Ok(sink.count()),
        Err(err) => Err((sink.effect_error_key(), err)),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn emit_commands_with_measurer(
    tree: &RetainedTree,
    anims: &AnimPool,
    focus: PaintFocusInfo,
    screen: Rect,
    measurer: Option<&dyn crate::layout::TextMeasurer>,
    out: &mut CommandList,
    custom: impl FnMut(Key, &StoredProps, &mut WidgetCanvas<'_>) -> Result<(), BuildError>,
    override_cb: impl FnMut(
        Key,
        NodeKind,
        &StoredProps,
        PaintState,
        &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError>,
) -> Result<(), BuildError> {
    let mut sink = CmdSink::Write(out);
    emit_commands_inner(
        tree,
        anims,
        focus,
        screen,
        measurer,
        &mut sink,
        custom,
        override_cb,
    )
}

#[allow(clippy::too_many_arguments)]
fn emit_commands_inner(
    tree: &RetainedTree,
    anims: &AnimPool,
    focus: PaintFocusInfo,
    screen: Rect,
    measurer: Option<&dyn crate::layout::TextMeasurer>,
    out: &mut CmdSink<'_>,
    mut custom: impl FnMut(Key, &StoredProps, &mut WidgetCanvas<'_>) -> Result<(), BuildError>,
    mut override_cb: impl FnMut(
        Key,
        NodeKind,
        &StoredProps,
        PaintState,
        &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError>,
) -> Result<(), BuildError> {
    out.reset(screen);

    let Some(root_idx) = tree.root.get() else {
        return Ok(());
    };

    let root = &tree.nodes[root_idx];
    out.set_root_bg(root.props.bg().unwrap_or(Rgb565::new(0, 0, 0)));

    let mut next_root = Some(root_idx as u16);
    let mut portal_done: u16 = 0;

    let mut outline_layer = None;
    let mut group_at = [0u16; MAX_DEPTH + 2];
    #[cfg(feature = "page-transitions")]
    let stage_slot = tree.page_stage.get().map(|s| s as u16);
    #[cfg(feature = "page-transitions")]
    let mut stage_rect = screen;
    #[cfg(feature = "page-transitions")]
    let mut stage_start: Option<u16> = None;
    #[cfg(feature = "page-transitions")]
    let mut stage_end: Option<u16> = None;
    #[cfg(feature = "page-transitions")]
    let mut main_end: Option<u16> = None;
    #[cfg(feature = "layers")]
    let mut caster_clips: [Option<Rect>; MAX_DEPTH + 2] = [None; MAX_DEPTH + 2];
    let mut order = RetainedOrder::new(tree);
    while let Some(root) = next_root {
        walk_page::<true>(&mut order, root, |frame| {
            let top = frame.depth;
            let node = &tree.nodes[usize::from(frame.slot)];
            if !node.occupied || !node.props.visible() { return Ok(false); }
            let effect = tree.effects.get(frame.slot as usize);
            let outline = crate::composition::body_outline(node.props.geometry, effect.composition);
            let projected_outline = effect.layer().is_some_and(|l| l.projection.0 != 0)
                && matches!(
                    outline,
                    crate::composition::Outline::Path(..)
                        | crate::composition::Outline::Circle
                        | crate::composition::Outline::Capsule
                );
            let shadow_in_group = projected_outline
                || effect
                    .composition
                    .is_some_and(|c| c.shadow_source == crate::composition::ShadowSource::Content);
            let rect = node.layout_rect;
            #[cfg(feature = "layers")]
            let clip = caster_clips[top].map_or(node.clip_rect, |r| {
                if node.kind.is_scroll_view() {
                    r.intersect(rect)
                } else {
                    r
                }
            });
            #[cfg(not(feature = "layers"))]
            let clip = node.clip_rect;
            #[cfg(feature = "layers")]
            let source_clip = if let Some(shadow) = effect.shadow
                && shadow_in_group
                && shadow.bounds(rect).intersects(clip)
            {
                // Capture the halo on the far side of a scrolling ancestor before clipping the output.
                Some(
                    if effect
                        .layer()
                        .is_some_and(|l| l.projection.0 != 0 || l.scale_permille != 1000)
                    {
                        rect
                    } else {
                        rect.intersect(
                            clip.union(
                                clip.translate(-i32::from(shadow.x), -i32::from(shadow.y))
                                    .expand(u32::from(shadow.blur)),
                            ),
                        )
                    },
                )
            } else if effect.layer().is_some_and(|l| l.scale_permille != 1000) {
                Some(rect)
            } else {
                caster_clips[top].map(|_| clip)
            };
            #[cfg(feature = "layers")]
            let mut adjusted;
            #[cfg(feature = "layers")]
            let node = if let Some(c) = source_clip {
                adjusted = *node;
                adjusted.clip_rect = c;
                adjusted.visible_rect = node.ink_rect.intersect(c);
                &adjusted
            } else {
                node
            };
            if frame.entering {
                #[cfg(feature = "page-transitions")]
                if stage_slot == Some(frame.slot) && stage_start.is_none() {
                    stage_start = Some(out.count() as u16);
                    stage_rect = rect.intersect(clip);
                }
                let visible = rect.intersects(node.clip_rect) && !node.visible_rect.is_empty();
                let part = tree.part_styles.get(usize::from(frame.slot));
                let is_focused = focus.focused_slot == Some(frame.slot);
                let resolved = part.for_state(node_visual_state(node, frame.slot, focus));
                let part = resolved.as_ref().unwrap_or(part);
                let sil = resolve_node_silhouette(
                    node,
                    effect.composition,
                    part,
                    anims,
                    is_focused && focus.ring_visible,
                );
                #[cfg(feature = "surfaces")]
                let has_custom_corners = part.corner_radii().is_some()
                    || part.checked_radii().is_some()
                    || part.pressed_radii().is_some();
                #[cfg(not(feature = "surfaces"))]
                let has_custom_corners = false;
                let morphed_radius = if has_custom_corners {
                    sil.radius.min(255) as u8
                } else {
                    node.props.radius
                };
                #[cfg(feature = "surfaces")]
                let eff_outline = if matches!(
                    sil.outline,
                    crate::composition::Outline::Path(..) | crate::composition::Outline::Circle
                ) {
                    sil.outline
                } else if has_custom_corners && let Some(mr) = sil.corners {
                    crate::composition::Outline::Corners(mr)
                } else if sil.smooth && matches!(sil.outline, crate::composition::Outline::Surface) {
                    crate::composition::Outline::SmoothSurface
                } else {
                    sil.outline
                };
                #[cfg(not(feature = "surfaces"))]
                let eff_outline = sil.outline;

                if crate::capacity::MAX_MODALS > 0
                    && node.kind == NodeKind::Modal
                    && node.has_active_scrim()
                {
                    out.set_effect_error_key(Some(node.key));
                    out.push(PaintCmd::Overlay {
                        rect: screen,
                        clip: screen,
                        color: node.props.overlay_color,
                        alpha: node.props.overlay_alpha.min(15),
                    })?;
                    out.set_effect_error_key(None);
                }
                #[cfg(feature = "layers")]
                let backdrop_end = out.count();
                group_at[top] = 0;
                let mut composite_shadow = None;
                #[cfg(feature = "surfaces")]
                if crate::capacity::SHADOWS
                    && !shadow_in_group
                    && let Some(ambient) = effect.ambient_shadow
                {
                    let ambient = if effect.press_depth.is_enabled() {
                        let press = resolve_press_alpha(node, effect.press_depth, anims);
                        ambient.apply_press_depth(press, effect.press_depth)
                    } else {
                        ambient
                    };
                    let (ambient, projection) = scale_shadow_with_layer(ambient, effect.layer());
                    push_shadow_cmd(
                        out,
                        eff_outline,
                        rect,
                        morphed_radius,
                        clip,
                        ambient,
                        projection,
                    )?;
                }
                if crate::capacity::SHADOWS
                    && let Some(shadow) = effect.shadow
                {
                    let shadow = if effect.press_depth.is_enabled() {
                        let press = resolve_press_alpha(node, effect.press_depth, anims);
                        shadow.apply_press_depth(press, effect.press_depth)
                    } else {
                        shadow
                    };
                    let (shadow, projection) = scale_shadow_with_layer(shadow, effect.layer());
                    if !rect.is_empty() && shadow.bounds(rect).intersects(clip) && shadow.alpha() > 0 {
                        if shadow_in_group {
                            composite_shadow = Some(shadow);
                        } else {
                            push_shadow_cmd(
                                out,
                                eff_outline,
                                rect,
                                morphed_radius,
                                clip,
                                shadow,
                                projection,
                            )?;
                        }
                    }
                }
                #[cfg(feature = "layers")]
                {
                    let isolated = effect.layer.is_some()
                        || composite_shadow.is_some()
                        || effect
                            .composition
                            .is_some_and(|c| !matches!(c.mask, crate::composition::Mask::Opaque));
                    if visible && isolated {
                        let layer = effect.layer.unwrap_or(crate::effects::Layer::OPAQUE);
                        let layer_source = if layer.scale_permille != 1000 {
                            rect
                        } else {
                            rect.intersect(node.clip_rect)
                        };
                        let layer_out = out.as_list_mut();
                        layer_out.effect_error_key = Some(node.key);
                        let reservation = layer_out.begin_layer(
                            node.key,
                            rect,
                            clip,
                            layer_source,
                            layer,
                            morphed_radius,
                            backdrop_end,
                        );
                        // A mask alone can also be composed in bounded RGB+A4 tiles.
                        let tile_mask = layer == crate::effects::Layer::OPAQUE
                            && composite_shadow.is_none()
                            && effect.composition.is_some_and(|c| c.masks_content());
                        if let Some(start) = match reservation {
                            Ok(start) => Some(start),
                            Err(BuildError::LayerPixels) if tile_mask => None,
                            Err(error) => return Err(error),
                        } {
                            let used_idx = usize::from(layer_out.used_layers) - 1;
                            let cache = &mut layer_out.layers.as_mut().unwrap()[used_idx];
                            cache.composition = effect
                                .composition
                                .copied()
                                .or_else(|| {
                                    node.props
                                        .geometry
                                        .map(|_| crate::composition::SurfaceComposition::DEFAULT)
                                })
                                .map(|c| crate::composition::SurfaceComposition {
                                    outline: eff_outline,
                                    ..c
                                });
                            cache.shadow = composite_shadow;
                            if let Some(shadow) = composite_shadow
                                && let PaintCmd::Group { rect: bounds, .. } = &mut layer_out.cmds[start]
                            {
                                *bounds = (*bounds).union(shadow.bounds(rect))
                            }
                            group_at[top] = (start + 1) as u16;
                        }
                        layer_out.effect_error_key = None;
                    }
                }
                #[cfg(feature = "surfaces")]
                if visible
                    && group_at[top] == 0
                    && let Some((cx_pm, cy_pm, radius)) = effect.reveal
                {
                    let cx = rect.x + (rect.w as i32 * i32::from(cx_pm)) / 1000;
                    let cy = rect.y + (rect.h as i32 * i32::from(cy_pm)) / 1000;
                    group_at[top] = (out.count() + 1) as u16;
                    out.push(PaintCmd::RevealGroup {
                        center: Point::new(cx, cy),
                        radius_px: radius,
                        end: 0,
                        rect,
                        clip,
                    })?;
                }
                if crate::capacity::MASKS
                    && visible
                    && group_at[top] == 0
                    && let Some(composition) = effect.composition
                    && composition.masks_content()
                {
                    group_at[top] = (out.count() + 1) as u16;
                    out.push(PaintCmd::MaskGroup {
                        slot: frame.slot,
                        rect,
                        clip,
                        composition,
                        radius: morphed_radius,
                        end: 0,
                    })?;
                }
                let _ = composite_shadow;
                if visible || node.has_active_scrim() {
                    let state = leaf_paint_state(tree, node, frame.slot, focus, anims);
                    let root_bg = out.root_bg();
                    let ctx = &BuiltinPaintCtx {
                        composition: effect.composition,
                        tree,
                        measurer,
                        state,
                        text: tree.text_cache(usize::from(frame.slot)),
                        node,
                        anims,
                        focus,
                        screen,
                        part,
                        slot: frame.slot,
                        root_bg,
                        in_tab_bar: node.kind == NodeKind::Tab
                            && node
                                .parent
                                .get()
                                .is_some_and(|i| tree.nodes[i].kind == NodeKind::TabBar),
                    };
                    out.set_effect_error_key(Some(node.key));
                    #[cfg(all(feature = "output-routing", liuli_output_behavior))]
                    let body_start = out.count();
                    let handled = ctx.paint_part(
                        crate::part_style::WidgetPart::Main,
                        rect,
                        node.clip_rect,
                        ctx.state_fg(),
                        15,
                        out,
                    )?;
                    if handled != PaintOverride::Handled {
                        if node.kind == NodeKind::Custom
                            || node.props.paint_mode() == PaintMode::Override
                        {
                            let mut canvas = ctx.canvas(rect, node.clip_rect, out.reborrow());
                            let done = (node.kind != NodeKind::Custom
                                || crate::capacity::has_kind(NodeKind::Custom))
                                && if let Some(paint) =
                                    crate::part_style::effective_behavior(&node.props, part)
                                        .and_then(|b| b.paint)
                                {
                                    tree.with_props(frame.slot as usize, |props| {
                                        paint(props, state, &mut canvas)
                                    })? == PaintOverride::Handled
                                } else {
                                    false
                                };
                            if !done {
                                if node.kind == NodeKind::Custom {
                                    tree.with_props(frame.slot as usize, |props| {
                                        custom(node.key, props, &mut canvas)
                                    })?;
                                } else if tree.with_props(frame.slot as usize, |props| {
                                    override_cb(node.key, node.kind, props, state, &mut canvas)
                                })? == PaintOverride::Default
                                {
                                    paint_builtin_node(ctx, out)?;
                                }
                            }
                        } else {
                            paint_builtin_node(ctx, out)?;
                        }
                    }
                    #[cfg(all(feature = "output-routing", liuli_output_behavior))]
                    if crate::capacity::has_output_behavior_kind(node.kind)
                        && (!node.first_child.is_some()
                            || (plain_box(node.kind)
                                && node.props.paint_mode() == PaintMode::Default
                                && !part.has_painter()))
                    {
                        record_span(ctx, out, body_start, out.count() - body_start);
                    }
                    if crate::capacity::TAB_INDICATOR && node.kind == NodeKind::TabBar {
                        paint_sliding_indicator(tree, ctx, out)?;
                    }
                    out.set_effect_error_key(None);
                }

                #[cfg(feature = "layers")]
                if node.first_child.is_some() && top + 1 < caster_clips.len() {
                    caster_clips[top + 1] = source_clip.map(|clip| {
                        let border = u32::from(node.props.border_width);
                        if node.kind.is_scroll_view() { clip.intersect(rect) }
                        else { clip.intersect(rect.inset(border, border, border, border)) }
                    });
                }
                // A plain leaf finishes here. Only containers and leaves with an
                // exit decoration need another visit.
                if !node.first_child.is_some() && group_at[top] == 0
                    && !(focus.ring_visible && is_focused) && !node.kind.is_scroll_view()
                    && node.kind != NodeKind::TabBar && !part.has_painter()
                    && !cfg!(feature = "page-transitions")
                { return Ok(false); }
            } else {
                // Stage post-children: ScrollY/ScrollX scrollbar & focus ring, then pop frame
                let clip = node.clip_rect;
                let rect = node.layout_rect;

                if crate::capacity::SCROLL && matches!(node.kind, NodeKind::ScrollY | NodeKind::ScrollX)
                {
                    let sb_part = tree.part_styles.get(usize::from(frame.slot));
                    let resolved = sb_part.for_state(node_visual_state(node, frame.slot, focus));
                    let sb_part = resolved.as_ref().unwrap_or(sb_part);
                    if let Some(thumb_rect) = node.scroll_thumb_rect(sb_part)
                        && !thumb_rect.intersect(clip).is_empty()
                    {
                        let thumb_color = sb_part.knob_color().unwrap_or(node.props.accent);
                        #[cfg(feature = "part-painters")]
                        let sb_handled = if sb_part.painter().is_some() {
                            let sb_ctx = BuiltinPaintCtx {
                                composition: effect.composition,
                                tree,
                                measurer,
                                node,
                                text: tree.text_cache(usize::from(frame.slot)),
                                anims,
                                focus,
                                screen,
                                part: sb_part,
                                slot: frame.slot,
                                root_bg: out.root_bg(),
                                in_tab_bar: false,
                                state: PaintState {
                                    pressed: node.pressed,
                                    focused: focus.focused_slot == Some(frame.slot)
                                        && focus.ring_visible,
                                    editing: false,
                                    checked: node.props.checked(),
                                    enabled: node.props.enabled(),
                                    ..PaintState::default()
                                },
                            };
                            sb_ctx.paint_part(
                                crate::part_style::WidgetPart::Knob,
                                thumb_rect,
                                clip,
                                thumb_color,
                                15,
                                out,
                            )? == PaintOverride::Handled
                        } else {
                            false
                        };
                        #[cfg(not(feature = "part-painters"))]
                        let sb_handled = false;
                        if !sb_handled {
                            out.push(PaintCmd::FillRoundedRect {
                                rect: thumb_rect,
                                clip,
                                color: thumb_color,
                                radius: sb_part.knob_radius().unwrap_or(1),
                                border_color: None,
                                border_width: 0,
                            })?;
                        }
                    }
                }

                if crate::capacity::TAB_INDICATOR
                    && node.kind == NodeKind::TabBar
                    && rect.intersects(node.clip_rect)
                    && !node.visible_rect.is_empty()
                {
                    let bar_ctx = BuiltinPaintCtx {
                        composition: effect.composition,
                        tree,
                        measurer,
                        node,
                        text: tree.text_cache(usize::from(frame.slot)),
                        anims,
                        focus,
                        screen,
                        part: tree.part_styles.get(usize::from(frame.slot)),
                        slot: frame.slot,
                        root_bg: out.root_bg(),
                        in_tab_bar: false,
                        state: PaintState::default(),
                    };
                    paint_sliding_invert_indicator(tree, &bar_ctx, out)?;
                }

                #[cfg(feature = "part-painters")]
                if rect.intersects(node.clip_rect) && !node.visible_rect.is_empty() {
                    let fg_part = tree.part_styles.get(usize::from(frame.slot));
                    let resolved = fg_part.for_state(node_visual_state(node, frame.slot, focus));
                    let fg_part = resolved.as_ref().unwrap_or(fg_part);
                    if fg_part.painter().is_some() {
                        let is_focused = focus.focused_slot == Some(frame.slot);
                        #[cfg(feature = "interactions")]
                        let is_hovered = focus.hovered_slot == Some(frame.slot);
                        #[cfg(feature = "interactions")]
                        let press_origin = if focus.press_origin_slot == Some(frame.slot) {
                            Some(focus.press_origin_local)
                        } else {
                            None
                        };
                        #[cfg(feature = "interactions")]
                        let hover_origin = node_hover_origin(tree, focus, frame.slot, node, rect);
                        let fg_ctx = BuiltinPaintCtx {
                            composition: effect.composition,
                            tree,
                            measurer,
                            node,
                            text: tree.text_cache(usize::from(frame.slot)),
                            anims,
                            focus,
                            screen,
                            part: fg_part,
                            slot: frame.slot,
                            root_bg: out.root_bg(),
                            in_tab_bar: false,
                            state: PaintState {
                                pressed: node.pressed,
                                focused: is_focused && focus.ring_visible,
                                editing: is_focused && focus.editing,
                                edit_segment: (is_focused
                                    && focus.editing
                                    && node.props.segments() > 1)
                                    .then_some(focus.edit_segment),
                                checked: node.props.checked(),
                                enabled: node.props.enabled(),
                                #[cfg(feature = "interactions")]
                                hovered: is_hovered,
                                #[cfg(feature = "interactions")]
                                press_origin,
                                #[cfg(feature = "interactions")]
                                hover_origin,
                                anim_progress: anims
                                    .cached_value(node.key, AnimProp::Style)
                                    .unwrap_or(0),
                            },
                        };
                        #[cfg(all(feature = "output-routing", liuli_output_behavior))]
                        let start = out.count();
                        fg_ctx.paint_part(
                            crate::part_style::WidgetPart::Foreground,
                            rect,
                            clip,
                            fg_ctx.state_fg(),
                            15,
                            out,
                        )?;
                        #[cfg(all(feature = "output-routing", liuli_output_behavior))]
                        if crate::capacity::has_output_behavior_kind(node.kind)
                            && out.count() != start
                            && let CmdSink::Write(list) = out
                        {
                            list.extend_behavior_span(frame.slot, start);
                        }
                    }
                }

                if focus.ring_visible && focus.focused_slot == Some(frame.slot) {
                    // Paint above adjacent controls and scrollbars in this flow, but below
                    // the next overlay sibling (for example a toast or a modal).
                    let mut layer = frame.slot;
                    while let Some(parent) = tree.visual_parent_slot(layer) {
                        let boundary = tree.effects.get(usize::from(layer));
                        if boundary.layer().is_some()
                            || boundary.composition.is_some_and(|c| c.masks_content())
                            || matches!(
                                tree.nodes[usize::from(parent)].kind,
                                NodeKind::Stack | NodeKind::Root | NodeKind::Modal
                            )
                        {
                            break;
                        }
                        layer = parent;
                    }
                    outline_layer = Some(layer);
                }
                let children_end = out.count() as u16;
                if outline_layer == Some(frame.slot)
                    && let Some(slot) = focus.focused_slot
                {
                    let focused = &tree.nodes[usize::from(slot)];
                    let part = tree.part_styles.get(usize::from(slot));
                    let resolved = part.for_state(node_visual_state(focused, slot, focus));
                    let part = resolved.as_ref().unwrap_or(part);
                    let focused_effect = tree.effects.get(usize::from(slot));
                    #[cfg(feature = "part-painters")]
                    let ring_handled = if part.painter().is_some() {
                        let r_clip = focused.clip_rect.intersect(screen);
                        let r_col = part.focused_border().unwrap_or(focused.props.focus_color);
                        let ring_ctx = BuiltinPaintCtx {
                            composition: focused_effect.composition,
                            tree,
                            measurer,
                            node: focused,
                            text: tree.text_cache(usize::from(slot)),
                            anims,
                            focus,
                            screen,
                            part,
                            slot,
                            root_bg: out.root_bg(),
                            in_tab_bar: false,
                            state: PaintState {
                                pressed: focused.pressed,
                                focused: true,
                                editing: focus.editing,
                                checked: focused.props.checked(),
                                enabled: focused.props.enabled(),
                                ..PaintState::default()
                            },
                        };
                        ring_ctx.paint_part(
                            crate::part_style::WidgetPart::FocusRing,
                            focused.layout_rect,
                            r_clip,
                            r_col,
                            15,
                            out,
                        )? == PaintOverride::Handled
                    } else {
                        false
                    };
                    #[cfg(not(feature = "part-painters"))]
                    let ring_handled = false;
                    if !ring_handled {
                        emit_focus_outline(
                            &focused_effect,
                            focused,
                            part,
                            anims,
                            screen,
                            focus.editing,
                            out,
                        )?;
                    }
                    outline_layer = None;
                }
                if group_at[top] != 0 {
                    let start = usize::from(group_at[top] - 1);
                    // The control's own focus decoration is above its content mask. Descendant
                    // decorations remain inside the ancestor group; rotating planes carry their ring.
                    let own_focus = focus.focused_slot == Some(frame.slot);
                    let end = if own_focus
                        && !effect
                            .layer()
                            .is_some_and(|l| l.projection.0 != 0 || l.scale_permille != 1000)
                    {
                        children_end
                    } else {
                        out.count() as u16
                    };
                    out.patch_group_end(start, end);
                }
                #[cfg(feature = "page-transitions")]
                if stage_slot == Some(frame.slot) && stage_start.is_some() && stage_end.is_none() {
                    stage_end = Some(out.count() as u16);
                }
            }
            Ok(true)
        })?;
        #[cfg(feature = "page-transitions")]
        if main_end.is_none() { main_end = Some(out.count() as u16); }
        next_root = if crate::node::HAS_OVERLAY_POOL {
            next_portal_overlay_slot(tree, &mut portal_done)
        } else { None };
    }
    #[cfg(feature = "page-transitions")]
    {
        let fallback_end = main_end.unwrap_or(out.count() as u16);
        let (r, range) = match (stage_start, stage_end) {
            (Some(s), Some(e)) => (stage_rect, (s, e)),
            (Some(s), None) => (stage_rect, (s, fallback_end)),
            _ => (screen, (0, fallback_end)),
        };
        out.set_stage(r, range);
    }
    #[cfg(feature = "layers")]
    {
        let layer_out = out.as_list_mut();
        let used = usize::from(layer_out.used_layers);
        if let Some(layers) = layer_out.layers.as_mut() {
            layers.truncate(used);
        }
    }
    Ok(())
}

fn leaf_paint_state(
    tree: &RetainedTree,
    node: &RetainedNode,
    slot: u16,
    focus: PaintFocusInfo,
    anims: &AnimPool,
) -> PaintState {
    let is_focused = focus.focused_slot == Some(slot);
    #[cfg(not(feature = "interactions"))]
    let _ = tree;
    let anim_progress = if node.motion.state() != crate::view::MotionState::None {
        anims
            .cached_value(node.key, AnimProp::Style)
            .unwrap_or_else(|| {
                node.motion_target_with_bounds(is_focused && focus.ring_visible, || {
                    tree.candidate_range(slot as usize, &node.props)
                })
            })
            .clamp(0, ANIM_SCALE)
    } else if node.kind == NodeKind::Toggle {
        anims
            .cached_value(node.key, AnimProp::ToggleKnob)
            .unwrap_or(if node.props.checked() { ANIM_SCALE } else { 0 })
            .clamp(0, ANIM_SCALE)
    } else {
        anims.cached_value(node.key, AnimProp::Custom0).unwrap_or(0)
    };
    #[cfg(feature = "interactions")]
    let is_hovered = focus.hovered_slot == Some(slot);
    #[cfg(feature = "interactions")]
    let press_origin = if focus.press_origin_slot == Some(slot) {
        Some(focus.press_origin_local)
    } else {
        None
    };
    #[cfg(feature = "interactions")]
    let hover_origin = node_hover_origin(tree, focus, slot, node, node.layout_rect);
    PaintState {
        pressed: node.pressed,
        focused: is_focused && focus.ring_visible,
        editing: is_focused && focus.editing,
        edit_segment: (is_focused && focus.editing && node.props.segments() > 1)
            .then_some(focus.edit_segment),
        checked: node.props.checked(),
        enabled: node.props.enabled(),
        #[cfg(feature = "interactions")]
        hovered: is_hovered,
        #[cfg(feature = "interactions")]
        press_origin,
        #[cfg(feature = "interactions")]
        hover_origin,
        anim_progress,
    }
}

fn node_visual_state(node: &RetainedNode, slot: u16, focus: PaintFocusInfo) -> VisualState {
    #[cfg(feature = "interactions")]
    let hovered = focus.hovered_slot == Some(slot);
    #[cfg(not(feature = "interactions"))]
    let hovered = false;
    let mut state = color_state_with(node, node.pressed, hovered);
    if focus.focused_slot == Some(slot) {
        if focus.ring_visible {
            state.0 |= VisualState::FOCUSED.0;
        }
        if focus.editing {
            state.0 |= VisualState::EDITING.0;
        }
    }
    state
}

fn color_state_with(node: &RetainedNode, pressed: bool, hovered: bool) -> VisualState {
    #[cfg(feature = "interactions")]
    let h = u8::from(hovered) * VisualState::HOVERED.0;
    #[cfg(not(feature = "interactions"))]
    let h = {
        let _ = hovered;
        0u8
    };
    VisualState(
        (u8::from(!node.props.enabled()) * VisualState::DISABLED.0)
            | (u8::from(pressed) * VisualState::PRESSED.0)
            | h
            | (u8::from(node.props.checked()) * VisualState::CHECKED.0),
    )
}

fn resolve_state_fg_with(node: &RetainedNode, part: &ResolvedParts, hovered: bool) -> Rgb565 {
    part.foreground(color_state_with(node, node.pressed, hovered), node.props.fg)
}

fn resolve_state_bg(node: &RetainedNode, part: &ResolvedParts, root_bg: Rgb565) -> Option<Rgb565> {
    state_background(node, part, root_bg, node.pressed)
}

fn resolve_state_bg_with(
    node: &RetainedNode,
    part: &ResolvedParts,
    root_bg: Rgb565,
    hovered: bool,
) -> Option<Rgb565> {
    state_background_with(node, part, root_bg, node.pressed, hovered)
}

fn state_background(
    node: &RetainedNode,
    part: &ResolvedParts,
    root_bg: Rgb565,
    pressed: bool,
) -> Option<Rgb565> {
    state_background_with(node, part, root_bg, pressed, false)
}

fn state_background_with(
    node: &RetainedNode,
    part: &ResolvedParts,
    root_bg: Rgb565,
    pressed: bool,
    hovered: bool,
) -> Option<Rgb565> {
    let state = color_state_with(node, pressed, hovered);
    if let Some(c) = part.background(state) {
        // A checked fill is the row's resting surface. Use the same press feedback
        // as an ordinary fill unless an interaction explicitly supplies its color.
        if pressed
            && state.contains(VisualState::CHECKED)
            && part.checked_bg().is_some()
            && part
                .background(VisualState(state.0 & !VisualState::CHECKED.0))
                .is_none()
        {
            return Some(apply_press_feedback(
                c,
                node.props.accent,
                node.props.press_feedback(),
            ));
        }
        return Some(c);
    }
    if pressed {
        match (node.props.bg(), node.props.press_feedback()) {
            (Some(c), fb) => Some(apply_press_feedback(c, node.props.accent, fb)),
            (None, crate::view::PressFeedback::None) => None,
            (None, fb)
                if matches!(node.kind, NodeKind::Button | NodeKind::Tab)
                    || !matches!(fb, crate::view::PressFeedback::Default) =>
            {
                Some(apply_press_feedback(root_bg, node.props.accent, fb))
            }
            (None, _) => None,
        }
    } else {
        node.props.bg()
    }
}

#[cfg(all(feature = "output-routing", liuli_output_behavior))]
fn plain_box(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Row | NodeKind::Column | NodeKind::Stack | NodeKind::Grid | NodeKind::Wrap
    )
}

fn paint_builtin_node(ctx: &BuiltinPaintCtx<'_>, out: &mut CmdSink<'_>) -> Result<(), BuildError> {
    let node = ctx.node;
    if !crate::capacity::has_kind(node.kind) {
        return Ok(());
    }
    let rect = node.layout_rect;
    let clip = node.clip_rect;
    match node.kind {
        NodeKind::Custom => Ok(()),
        NodeKind::Root if !ctx.part.is_empty() => emit_box_bg_and_border(ctx, out),
        NodeKind::Root => {
            if let Some(bg) = node.props.bg() {
                out.push(PaintCmd::FillRect {
                    rect,
                    clip,
                    color: bg,
                })?;
            }
            Ok(())
        }
        NodeKind::Row
        | NodeKind::Column
        | NodeKind::Stack
        | NodeKind::ScrollY
        | NodeKind::ScrollX
        | NodeKind::Grid
        | NodeKind::TabPanel
        | NodeKind::TabBar
        | NodeKind::Wrap
        | NodeKind::CustomContainer => emit_box_bg_and_border(ctx, out),
        NodeKind::Modal if crate::capacity::MAX_MODALS > 0 => emit_box_bg_and_border(ctx, out),
        NodeKind::Modal => Ok(()),
        NodeKind::Label => paint_palette_leaf(ctx, out, paint_label_node),
        NodeKind::Tab if crate::capacity::has_kind(NodeKind::Tab) => {
            if crate::capacity::TAB_INDICATOR {
                paint_tab(ctx, out)
            } else {
                paint_button_node(ctx, out)
            }
        }
        NodeKind::Button if crate::capacity::has_kind(NodeKind::Button) => {
            paint_palette_leaf(ctx, out, paint_button_node)
        }
        NodeKind::Toggle if crate::capacity::has_kind(NodeKind::Toggle) => {
            #[cfg(feature = "output-routing")]
            let start = out.count();
            paint_toggle_parts(ctx, true, true, out)?;
            #[cfg(feature = "output-routing")]
            if crate::capacity::has_output_kind(NodeKind::Toggle) {
                record_control_span(ctx, out, start, 2);
            }
            Ok(())
        }
        NodeKind::Slider if crate::capacity::has_kind(NodeKind::Slider) => {
            let start = out.count();
            paint_slider_parts(ctx, true, true, out)?;
            if cfg!(liuli_output_palette)
                && crate::capacity::has_output_palette_kind(NodeKind::Slider)
            {
                record_control_span(ctx, out, start, out.count() - start);
            } else if cfg!(liuli_output_slider) {
                record_control_span(ctx, out, start, 3);
            }
            Ok(())
        }
        NodeKind::ProgressBar if crate::capacity::has_kind(NodeKind::ProgressBar) => {
            #[cfg(feature = "output-routing")]
            let start = out.count();
            paint_progress_bar_node(ctx, out)?;
            #[cfg(feature = "output-routing")]
            if crate::capacity::has_output_kind(NodeKind::ProgressBar) {
                record_control_span(ctx, out, start, 2);
            }
            Ok(())
        }
        NodeKind::Sparkline
            if crate::capacity::MAX_SPARKLINES > 0
                && crate::capacity::has_kind(NodeKind::Sparkline) =>
        {
            emit_box_bg_and_border(ctx, out)?;
            let inner = rect.inset(
                node.props.padding.left as u32,
                node.props.padding.top as u32,
                node.props.padding.right as u32,
                node.props.padding.bottom as u32,
            );
            let eff_clip = clip.intersect(inner);
            if !eff_clip.is_empty() {
                let range = ctx.tree.candidate_range(ctx.slot as usize, &ctx.node.props);
                out.push(PaintCmd::Sparkline {
                    rect: inner,
                    clip: eff_clip,
                    color: ctx.part.indicator_color().unwrap_or(node.props.accent),
                    series: node.props.series,
                    min: range.min,
                    max: range.max,
                    stroke_width: ctx.part.sparkline_width().unwrap_or(1).max(1),
                })?;
            }
            Ok(())
        }
        NodeKind::Tab
        | NodeKind::Button
        | NodeKind::Toggle
        | NodeKind::Slider
        | NodeKind::ProgressBar
        | NodeKind::Sparkline => Ok(()),
    }
}

fn paint_palette_leaf(
    ctx: &BuiltinPaintCtx<'_>,
    out: &mut CmdSink<'_>,
    paint: impl FnOnce(&BuiltinPaintCtx<'_>, &mut CmdSink<'_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    #[cfg(all(feature = "output-routing", liuli_output_palette))]
    let start = out.count();
    paint(ctx, out)?;
    #[cfg(all(feature = "output-routing", liuli_output_palette))]
    if crate::capacity::has_output_palette_kind(ctx.node.kind) {
        record_control_span(ctx, out, start, out.count() - start);
    }
    Ok(())
}

/// Parts of a label in paint order. The target supplies its box, glyph and
/// text primitives. Both immediate surfaces and a retained command sink use
/// the same content boxes and clipping decisions.
pub enum LabelPart {
    Background,
    Icon(Rect),
    Text(Rect),
}

pub fn paint_label<E>(
    inner: Rect, icon: Option<Rect>, clip: Rect,
    mut paint: impl FnMut(LabelPart, Rect) -> Result<(), E>,
) -> Result<(), E> {
    paint(LabelPart::Background, clip)?;
    let text_clip = if let Some(icon) = icon {
        let visible = icon.intersect(clip);
        if !visible.is_empty() { paint(LabelPart::Icon(icon), visible)?; }
        clip.intersect(inner)
    } else { clip };
    if !text_clip.is_empty() { paint(LabelPart::Text(inner), text_clip)?; }
    Ok(())
}

fn paint_label_node(ctx: &BuiltinPaintCtx<'_>, out: &mut CmdSink<'_>) -> Result<(), BuildError> {
    let node = ctx.node;
    let (icon, inner) = crate::layout::label_boxes(node, ctx.part, node.layout_rect);
    paint_label(inner, icon, node.clip_rect, |part, clip| match part {
        LabelPart::Background => emit_box_bg_and_border(ctx, out),
        LabelPart::Icon(rect) => paint_content_icon(ctx, rect, clip, ctx.state_fg(), out),
        LabelPart::Text(inner) => emit_label_text(ctx, inner, clip, out),
    })
}

fn emit_label_text(
    ctx: &BuiltinPaintCtx<'_>, inner: Rect, clip: Rect, out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    let node = ctx.node;
    let Point {
        x: text_x,
        y: text_y,
    } = crate::layout::label_text_origin(node, ctx.text, inner);
    let align = node.props.effective_text_align();
    let font = ctx
        .text
        .resolved_font(node.props.fit_font(), node.props.font());
    let ellipsis = node.props.ellipsis();
    let text_style = node
        .props
        .text_style()
        .with_resolved_align(node.props.is_rtl());
    let mut text_clip = clip;
    if ctx.text.valid() {
        let text_size = ctx.text.size();
        if ctx.text.align() == align
            && (align == TextAlign::Start || ctx.text.wrap_width() == inner.w)
        {
            let mut rel_ink = ctx.text.rel_ink();
            if text_style.underline() || text_style.strikethrough() {
                rel_ink = rel_ink.union(Rect::new(
                    0,
                    0,
                    text_size.width.max(1),
                    text_size.height.saturating_add(3),
                ));
            }
            text_clip = clip.intersect(rel_ink.translate(text_x, text_y));
        }
    }
    if !text_clip.is_empty() {
        let eff_max_lines =
            if ctx.text.valid() && node.props.max_lines == 0 && ellipsis.is_enabled() {
                let lines = u32::from(ctx.text.lines());
                if lines > 0 {
                    let step = (ctx.text.size().height / lines).max(1);
                    let trail = node.props.line_spacing.max(0) as u32;
                    inner
                        .h
                        .saturating_add(trail)
                        .saturating_div(step)
                        .clamp(1, 255) as u8
                } else {
                    1
                }
            } else {
                node.props.max_lines
            };
        out.push(PaintCmd::text_full(
            Point::new(text_x, text_y),
            text_clip,
            TextId(ctx.slot),
            ctx.state_fg(),
            inner.w,
            eff_max_lines,
            ellipsis,
            font,
            align,
            text_style,
            node.props.letter_spacing,
            node.props.line_spacing,
        ))?;
    }
    Ok(())
}

fn paint_button_node(ctx: &BuiltinPaintCtx<'_>, out: &mut CmdSink<'_>) -> Result<(), BuildError> {
    let node = ctx.node;
    let part = ctx.part;
    let mut bg = ctx.state_bg();
    if node.motion.state() == crate::view::MotionState::Pressed
        && let Some(p) = ctx.anims.cached_value(node.key, AnimProp::Style)
    {
        let hov = ctx.is_hovered();
        let off = state_background_with(node, part, ctx.root_bg, false, hov);
        let on = state_background_with(node, part, ctx.root_bg, true, hov);
        bg = match p {
            ..=0 => off,
            ANIM_SCALE.. => on,
            _ => {
                on.map(|color| blend_rgb565_scale(off.unwrap_or(ctx.root_bg), color, p, ANIM_SCALE))
            }
        };
    }
    emit_box_fill(ctx, bg, out)?;

    paint_control_content(ctx, out)
}

#[derive(Copy, Clone)]
pub struct ControlContent {
    pub inner: Rect,
    pub text: Point,
    pub wrap_w: u32,
    pub align: TextAlign,
    pub icon: Option<Rect>,
    pub bounds: Rect,
}

fn control_content(
    node: &RetainedNode,
    part: &ResolvedParts,
    text: &crate::node::TextCache,
) -> ControlContent {
    let rect = node.layout_rect;
    let inner = rect.inset(
        node.props.padding.left as u32,
        node.props.padding.top as u32,
        node.props.padding.right as u32,
        node.props.padding.bottom as u32,
    );
    let rtl = node.props.is_rtl();
    let icon = crate::part_style::ContentIcon::for_button_or_tab(
        node.kind,
        node.props.icon,
        part,
        rect.w,
        rtl,
    );
    let has_icon = icon.is_some();
    let (icon_sz, gap_w, icon_pos) = icon.map_or_else(
        || {
            (
                0,
                0,
                part.icon_pos()
                    .unwrap_or(IconPosition::Leading)
                    .resolve(rtl),
            )
        },
        |i| (i.size, i.gap, i.position),
    );
    let measured = if text.valid() { text.size() } else { crate::geometry::Size::new(0, 16) };
    ControlContent::arrange(inner, measured, node.props.text_align(), rtl,
        icon_pos, icon_sz, icon_sz, gap_w, has_icon, true)
}

impl ControlContent {
    /// Lay out the caption and icon of a button. Grouped content is centered
    /// as a unit; edge-aligned buttons reserve the icon slot at the edge.
    #[inline]
    pub fn arrange(
        inner: Rect, measured: crate::geometry::Size, align: TextAlign, rtl: bool,
        icon_pos: IconPosition, icon_sz: u32, icon_h: u32, gap_w: u32,
        has_icon: bool, group: bool,
    ) -> Self {
        let (text_w, text_h) = (measured.width, measured.height);
        let icon_span = if has_icon { icon_sz + gap_w } else { 0 };
        let eff_non_start_align = if rtl && align == TextAlign::End { TextAlign::Start } else { align };
        let (text_x, text_y, wrap_w, cmd_align, icon_pt) = match icon_pos {
            IconPosition::Left | IconPosition::Right => {
                let ty = if inner.h > text_h {
                    inner.y + ((inner.h - text_h) / 2) as i32
                } else {
                    inner.y
                };
                let iy = inner.y + ((inner.h.saturating_sub(icon_h)) / 2) as i32;
                let ww = inner.w.saturating_sub(icon_span);
                if group && align == TextAlign::Start {
                    let total_w = icon_sz + gap_w + text_w;
                    let start_x = if inner.w > total_w {
                        inner.x + ((inner.w - total_w) / 2) as i32
                    } else {
                        inner.x
                    };
                    if has_icon && icon_pos == IconPosition::Right {
                        let ix = start_x + text_w as i32 + gap_w as i32;
                        (start_x, ty, ww, TextAlign::Start, Some(Point::new(ix, iy)))
                    } else if has_icon {
                        (
                            start_x + icon_span as i32,
                            ty,
                            ww,
                            TextAlign::Start,
                            Some(Point::new(start_x, iy)),
                        )
                    } else {
                        (start_x, ty, ww, TextAlign::Start, None)
                    }
                } else if has_icon && icon_pos == IconPosition::Right {
                    let ix = inner.x + inner.w.saturating_sub(icon_sz) as i32;
                    (
                        inner.x,
                        ty,
                        ww,
                        eff_non_start_align,
                        Some(Point::new(ix, iy)),
                    )
                } else if has_icon {
                    (
                        inner.x + icon_span as i32,
                        ty,
                        ww,
                        eff_non_start_align,
                        Some(Point::new(inner.x, iy)),
                    )
                } else {
                    (inner.x, ty, ww, eff_non_start_align, None)
                }
            }
            IconPosition::Top | IconPosition::Bottom => {
                let total_h = icon_sz + gap_w + text_h;
                let top_y = if inner.h > total_h {
                    inner.y + ((inner.h - total_h) / 2) as i32
                } else {
                    inner.y
                };
                let ix = inner.x + ((inner.w.saturating_sub(icon_sz)) / 2) as i32;
                let (iy, ty) = if icon_pos == IconPosition::Top {
                    (top_y, top_y + (icon_sz + gap_w) as i32)
                } else {
                    (top_y + (text_h + gap_w) as i32, top_y)
                };
                (
                    inner.x,
                    ty,
                    inner.w,
                    eff_non_start_align,
                    has_icon.then_some(Point::new(ix, iy)),
                )
            }
            IconPosition::Leading | IconPosition::Trailing => unreachable!(),
        };

        let icon = icon_pt.map(|ip| Rect::new(ip.x, ip.y, icon_sz, icon_h));
        let spare = wrap_w.saturating_sub(text_w);
        let label_x = text_x
            + match cmd_align {
                TextAlign::Start => 0,
                TextAlign::Center => spare / 2,
                TextAlign::End => spare,
            } as i32;
        let label = Rect::new(label_x, text_y, text_w.min(wrap_w), text_h);
        let bounds = icon.map_or(label, |r| r.union(label)).intersect(inner);
        ControlContent {
            inner,
            text: Point::new(text_x, text_y),
            wrap_w,
            align: cmd_align,
            icon,
            bounds,
        }
    }

    /// Paint the two parts of a button in their stacking order. The sink can
    /// write the part immediately or append it to the current command span.
    #[inline]
    pub fn paint<E>(&self, clip: Rect, mut part: impl FnMut(ButtonContentPart, Rect) -> Result<(), E>) -> Result<(), E> {
        let clip = clip.intersect(self.inner);
        if let Some(icon) = self.icon {
            part(ButtonContentPart::Icon(icon), clip)?;
        }
        if !clip.is_empty() {
            part(ButtonContentPart::Text { origin: self.text, width: self.wrap_w, align: self.align }, clip)?;
        }
        Ok(())
    }

}

pub enum ButtonContentPart {
    Icon(Rect),
    Text { origin: Point, width: u32, align: TextAlign },
}

fn paint_control_content(
    ctx: &BuiltinPaintCtx<'_>,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    draw_control_content(ctx, control_content(ctx.node, ctx.part, ctx.text), out)
}

fn paint_content_icon(
    ctx: &BuiltinPaintCtx<'_>,
    rect: Rect,
    clip: Rect,
    foreground: Rgb565,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    let color = ctx.part.icon_color().unwrap_or(foreground);
    if ctx.paint_part(
        crate::part_style::WidgetPart::Icon,
        rect,
        clip,
        color,
        15,
        out,
    )? == PaintOverride::Default
    {
        #[cfg(feature = "part-painters")]
        if ctx.node.props.icon == IconKind::Custom
            && let Some(icon_painter) = ctx.part.icon_painter()
        {
            let local = Rect::new(0, 0, rect.w, rect.h);
            let mut canvas = ctx.canvas(rect, clip, out.reborrow());
            return (icon_painter.0)(local, color, &mut canvas);
        }
        out.push(PaintCmd::Icon {
            rect,
            clip,
            kind: ctx.node.props.icon,
            color,
        })?;
    }
    Ok(())
}

fn draw_control_content(
    ctx: &BuiltinPaintCtx<'_>,
    content: ControlContent,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    let node = ctx.node;
    let fg_col = ctx.state_fg();
    content.paint(node.clip_rect, |part, clip| {
        let (origin, wrap_w, cmd_align) = match part {
            ButtonContentPart::Icon(rect) => {
                if crate::capacity::BUTTON_OR_TAB_ICONS {
                    paint_content_icon(ctx, rect, clip, fg_col, out)?;
                }
                return Ok(());
            }
            ButtonContentPart::Text { origin, width, align } => (origin, width, align),
        };
        let font = ctx.text.resolved_font(node.props.fit_font(), node.props.font());
        let text_style = node.props.text_style().with_resolved_align(true);
        let text_clip = if ctx.text.valid()
            && ctx.text.align() == cmd_align
            && (cmd_align == TextAlign::Start || ctx.text.wrap_width() == wrap_w)
        {
            let mut rel_ink = ctx.text.rel_ink();
            if text_style.underline() || text_style.strikethrough() {
                let text_size = ctx.text.size();
                rel_ink = rel_ink.union(Rect::new(
                    0,
                    0,
                    text_size.width.max(1),
                    text_size.height.saturating_add(3),
                ));
            }
            clip.intersect(rel_ink.translate(origin.x, origin.y))
        } else {
            clip
        };
        if !text_clip.is_empty() {
            out.push(PaintCmd::text_full(
                origin,
                text_clip,
                TextId(ctx.slot),
                fg_col,
                wrap_w,
                node.props.max_lines.max(1),
                node.props.ellipsis(),
                font,
                cmd_align,
                text_style,
                node.props.letter_spacing,
                node.props.line_spacing,
            ))?;
        }
        Ok(())
    })
}

fn toggle_track_color<const N: usize>(
    props: &crate::view::PackedProps<N>,
    part: &ResolvedParts,
    progress: i32,
) -> Rgb565 {
    let track_off = part
        .track_color()
        .or_else(|| props.bg())
        .unwrap_or(Rgb565::new(10, 20, 10));
    let track_on = part
        .indicator_color()
        .or_else(|| part.checked_bg())
        .unwrap_or(props.accent);
    blend_rgb565_scale(track_off, track_on, progress, ANIM_SCALE)
}

fn toggle_knob_bounds(
    rect: Rect,
    track: Rect,
    part: &ResolvedParts,
    rtl: bool,
    progress: i32,
) -> Option<Rect> {
    let (track_x, track_y, track_w, track_h) = (track.x, track.y, track.w, track.h);
    let inset = u32::from(
        part.indicator_inset()
            .unwrap_or(((track_h / 4).min(2)) as u8),
    );
    let default_knob = track_h.saturating_sub(inset * 2).min(track_w);
    let (kw, kh) = part
        .knob_size()
        .map(|(w, h)| {
            (
                rect.w.min(u32::from(w.max(2))),
                rect.h.min(u32::from(h.max(2))),
            )
        })
        .unwrap_or((default_knob, default_knob));
    if kw > 0 && kh > 0 {
        let travel = track_w.saturating_sub(kw.saturating_add(inset * 2)) as i32;
        let off = (travel * progress + ANIM_SCALE / 2) / ANIM_SCALE;
        let knob_x = if rtl {
            track_x + inset as i32 + travel - off
        } else {
            track_x + inset as i32 + off
        };
        let knob_y = track_y + ((track_h as i32 - kh as i32) / 2);
        Some(Rect::new(knob_x, knob_y, kw, kh))
    } else {
        None
    }
}

fn paint_toggle_parts(
    ctx: &BuiltinPaintCtx<'_>,
    draw_track: bool,
    draw_knob: bool,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    let node = ctx.node;
    let rect = node.layout_rect;
    let clip = node.clip_rect;
    let part = ctx.part;
    if rect.is_empty() {
        return Ok(());
    }
    let track_rect = crate::composition::PartBounds::ToggleTrack.resolve(rect, part);
    let default_progress = if node.props.checked() { ANIM_SCALE } else { 0 };
    let progress = ctx
        .anims
        .cached_value(
            node.key,
            if node.motion.state() == crate::view::MotionState::Checked {
                AnimProp::Style
            } else {
                AnimProp::ToggleKnob
            },
        )
        .unwrap_or(default_progress)
        .clamp(0, ANIM_SCALE);

    if draw_track {
        let track_color = toggle_track_color(&node.props, part, progress);
        let r = part.track_radius().unwrap_or((track_rect.h / 2) as u8);
        let role = if node.props.checked() && part.fill(WidgetPart::Indicator).is_some() {
            WidgetPart::Indicator
        } else {
            WidgetPart::Track
        };
        rounded_part(
            ctx,
            out,
            role,
            track_rect,
            clip,
            track_rect.w,
            r,
            Some(track_color),
            part.track_border_color()
                .or_else(|| node.props.border_color()),
            part.track_border_width().unwrap_or(node.props.border_width),
        )?;
    }
    if draw_knob
        && let Some(knob) =
            toggle_knob_bounds(rect, track_rect, part, node.props.is_rtl(), progress)
    {
        rounded_part(
            ctx,
            out,
            WidgetPart::Knob,
            knob,
            clip,
            knob.w,
            part.knob_radius().unwrap_or((knob.h / 2) as u8),
            Some(part.knob_color().unwrap_or_else(|| ctx.state_fg())),
            part.knob_border_color(),
            part.knob_border_width()
                .unwrap_or(u8::from(part.knob_border_color().is_some())),
        )?;
    }
    Ok(())
}

fn animated_width(ctx: &BuiltinPaintCtx<'_>, width: u32, final_width: u32) -> u32 {
    let node = ctx.node;
    if node.motion.state() == crate::view::MotionState::Value
        && let Some(p) = ctx.anims.cached_value(node.key, AnimProp::Style)
        && p != node.motion_target_with_bounds(false, || {
            ctx.tree.candidate_range(ctx.slot as usize, &ctx.node.props)
        })
    {
        return (u64::from(width) * p.clamp(0, ANIM_SCALE) as u64 / ANIM_SCALE as u64) as u32;
    }
    final_width
}

fn slider_fill(p: NumericRange, value: i16, width: u32) -> u32 {
    let min = i64::from(p.min);
    let span = (i64::from(p.max) - min).max(1);
    let value = i64::from(value.clamp(p.min, p.max.max(p.min))) - min;
    (i64::from(width) * value / span) as u32
}

// The node budget determines the number of slot bits. The remaining bits encode
// a complete body length and hover state in the same two-word entry.
const SPAN_SHIFT: u32 = usize::BITS - crate::capacity::MAX_NODES.saturating_sub(1).leading_zeros();
const SPAN_SLOT_MASK: u16 = (1 << SPAN_SHIFT) - 1;
// MAX_COMMANDS is at most 65534. Every nonempty paint range starts below this value.
const ANIMATION_PENDING: u16 = u16::MAX - 1;
const SPAN_HOVERED: u16 = 1 << 15;
const MAX_SPAN: usize = (0x7fff >> SPAN_SHIFT) as usize;
const _: () = assert!(crate::capacity::MAX_NODES <= SPAN_SLOT_MASK as usize + 1);

fn record_control_span(
    ctx: &BuiltinPaintCtx<'_>,
    out: &mut CmdSink<'_>,
    start: usize,
    expected: usize,
) {
    if ctx.node.props.paint_mode() == PaintMode::Default && !ctx.part.has_painter() {
        record_span(ctx, out, start, expected);
    }
}

fn record_span(ctx: &BuiltinPaintCtx<'_>, out: &mut CmdSink<'_>, start: usize, expected: usize) {
    #[allow(irrefutable_let_patterns)]
    if let CmdSink::Write(list) = out
        && expected <= MAX_SPAN
        && list.count == start + expected
    {
        let count = list.tracked_control_count();
        let stable = crate::capacity::MAX_ANIMATIONS == 0
            || ctx.node.motion.state() == crate::view::MotionState::None
            || ctx.node.has_value_motion();
        let tag = ctx.slot
            | ((expected as u16) << SPAN_SHIFT)
            | if ctx.is_hovered() { SPAN_HOVERED } else { 0 };
        for (slot, first) in &mut list.control_spans[..count] {
            if (stable || *first == ANIMATION_PENDING) && *slot & SPAN_SLOT_MASK == ctx.slot {
                *slot = tag;
                *first = start as u16;
            }
        }
    }
}

#[cfg(feature = "output-routing")]
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct ControlPatch {
    first: u16,
    part_rect: Rect,
    track_color: Option<Rgb565>,
    part_color: Option<Rgb565>,
    part_radius: Option<u8>,
}

#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct SliderPatch {
    first: usize,
    indicator: Rect,
    knob: Rect,
}

impl CommandList {
    fn tracked_control_count(&self) -> usize {
        usize::from(self.control_count.first().copied().unwrap_or(0))
    }

    #[doc(hidden)]
    pub fn track_controls(&mut self, slots: impl Iterator<Item = u16>) {
        let Some(count) = self.control_count.first_mut() else {
            return;
        };
        *count = 0;
        for (entry, slot) in self.control_spans.iter_mut().zip(slots) {
            *entry = (slot, u16::MAX);
            *count += 1;
        }
    }

    /// Reuse resource-only binding entries and spare capacity for animation owners.
    /// Excess owners and bodies without a verified span use the full emitter.
    #[cfg(all(feature = "output-routing", liuli_output_widget))]
    #[doc(hidden)]
    pub fn track_animation_slots(
        &mut self,
        slots: impl Iterator<Item = u16>,
        reusable: impl Fn(usize) -> bool,
    ) {
        let mut n = self.tracked_control_count();
        for slot in slots {
            if self.control_spans[..n]
                .iter()
                .any(|&(tag, _)| tag & SPAN_SLOT_MASK == slot)
            {
                continue;
            }
            let free = (0..n).find(|&i| self.control_spans[i].1 == u16::MAX && reusable(i));
            if let Some(i) = free {
                self.control_spans[i] = (slot, ANIMATION_PENDING);
            } else if n < self.control_spans.len() {
                self.control_spans[n] = (slot, ANIMATION_PENDING);
                n += 1;
            } else {
                break;
            }
        }
        if let Some(count) = self.control_count.first_mut() {
            *count = n as u8;
        }
    }

    #[cfg(all(feature = "output-routing", liuli_output_widget))]
    #[doc(hidden)]
    pub fn animation_binding(&self, tree: &RetainedTree, key: Key) -> Option<(usize, u16)> {
        self.control_spans[..self.tracked_control_count()]
            .iter()
            .enumerate()
            .find_map(|(index, &(tag, first))| {
                let slot = tag & SPAN_SLOT_MASK;
                (first < ANIMATION_PENDING && tree.nodes[usize::from(slot)].key == key)
                    .then_some((index, slot))
            })
    }

    #[doc(hidden)]
    pub fn track_sliders(&mut self, slots: impl Iterator<Item = u16>) {
        self.track_controls(slots)
    }

    // The prepared binding index is identical in the routing table and command list.
    fn control_span(&self, binding: usize, slot: u16) -> Option<(u16, usize, bool)> {
        let &(tagged, start) = self.control_spans[..self.tracked_control_count()].get(binding)?;
        (tagged & SPAN_SLOT_MASK == slot && start < ANIMATION_PENDING).then_some((
            start,
            usize::from((tagged & !SPAN_HOVERED) >> SPAN_SHIFT),
            tagged & SPAN_HOVERED != 0,
        ))
    }

    /// The default painter records only complete track/indicator/knob triples.
    /// Validate before touching any of the live commands.
    #[doc(hidden)]
    #[cfg(not(liuli_page_ranges))]
    pub fn slider_patch(&self, slot: u16, node: &RetainedNode, value: i16) -> Option<SliderPatch> {
        let binding = self.control_spans[..self.tracked_control_count()]
            .iter()
            .position(|(s, _)| *s & SPAN_SLOT_MASK == slot)?;
        self.slider_patch_at(binding, slot, node, value)
    }

    #[doc(hidden)]
    #[cfg(not(liuli_page_ranges))]
    pub fn slider_patch_at(
        &self,
        binding: usize,
        slot: u16,
        node: &RetainedNode,
        value: i16,
    ) -> Option<SliderPatch> {
        self.slider_patch_with_bounds_at(binding, slot, node, node.props.numeric_range(), value)
    }

    #[doc(hidden)]
    pub fn slider_patch_with_bounds_at(
        &self,
        binding: usize,
        slot: u16,
        node: &RetainedNode,
        bounds: NumericRange,
        value: i16,
    ) -> Option<SliderPatch> {
        if !cfg!(liuli_output_slider) {
            return None;
        }
        let (first, 3, _) = self.control_span(binding, slot)? else {
            return None;
        };
        let first = usize::from(first);
        let [
            PaintCmd::FillRoundedRect { rect: track, .. },
            PaintCmd::FillRoundedRect {
                rect: indicator, ..
            },
            PaintCmd::FillRoundedRect { rect: knob, .. },
        ] = self.cmds[..self.count].get(first..first + 3)?
        else {
            return None;
        };
        let fill = slider_fill(bounds, value, track.w);
        if fill == 0 {
            return None;
        }
        let rtl = node.props.is_rtl();
        let indicator = Rect {
            x: track.x + if rtl { (track.w - fill) as i32 } else { 0 },
            w: fill,
            ..*indicator
        };
        let knob = Rect {
            x: node.layout_rect.x + if rtl { track.w - fill } else { fill } as i32,
            ..*knob
        };
        Some(SliderPatch {
            first,
            indicator,
            knob,
        })
    }

    /// Prepare a value change using the default painter's indicator geometry.
    #[cfg(feature = "output-routing")]
    #[doc(hidden)]
    pub fn progress_patch_at(
        &self,
        binding: usize,
        slot: u16,
        tree: &RetainedTree,
        value: i16,
    ) -> Option<ControlPatch> {
        if !crate::capacity::has_output_kind(NodeKind::ProgressBar) {
            return None;
        }
        let (first, 2, _) = self.control_span(binding, slot)? else {
            return None;
        };
        let node = &tree.nodes[usize::from(slot)];
        if node.kind != NodeKind::ProgressBar {
            return None;
        }
        let [
            PaintCmd::FillRoundedRect {
                radius,
                border_color,
                border_width,
                ..
            },
            PaintCmd::FillRoundedRect { clip, .. },
        ] = self.cmds[..self.count].get(usize::from(first)..usize::from(first) + 2)?
        else {
            return None;
        };
        let part = tree.part_styles.get(usize::from(slot));
        let track = progress_track(node, part, *border_color, *border_width);
        let fill = track.indicator(tree.numeric_range(slot as usize), value, PixelSnap::Nearest, |_, w| w);
        if fill.is_empty() { return None; }
        let (rect, next_clip, radius, _) = indicator_shape(&track, fill, node.clip_rect, *radius, part);
        if *clip != next_clip {
            return None;
        }
        Some(ControlPatch {
            first,
            part_rect: rect,
            track_color: None,
            part_color: None,
            part_radius: Some(radius),
        })
    }

    /// An animated toggle needs the animation installed by normal reconciliation.
    #[cfg(feature = "output-routing")]
    #[doc(hidden)]
    pub fn toggle_patch_at(
        &self,
        binding: usize,
        slot: u16,
        tree: &RetainedTree,
        checked: bool,
        #[cfg(liuli_output_toggle_motion)] progress: i32,
    ) -> Option<ControlPatch> {
        if !crate::capacity::has_output_kind(NodeKind::Toggle) {
            return None;
        }
        let (first, 2, hovered) = self.control_span(binding, slot)? else {
            return None;
        };
        let node = &tree.nodes[usize::from(slot)];
        if node.kind != NodeKind::Toggle {
            return None;
        }
        let [
            PaintCmd::FillRoundedRect { rect: track, .. },
            PaintCmd::FillRoundedRect { .. },
        ] = self.cmds[..self.count].get(usize::from(first)..usize::from(first) + 2)?
        else {
            return None;
        };
        let part = tree.part_styles.get(usize::from(slot));
        if part.has_fills() {
            return None;
        }
        #[cfg(not(liuli_output_toggle_motion))]
        let progress = if checked { ANIM_SCALE } else { 0 };
        let rect = toggle_knob_bounds(
            node.layout_rect,
            *track,
            part,
            node.props.is_rtl(),
            progress,
        )?;
        let track_color = toggle_track_color(&node.props, part, progress);
        let mut state = color_state_with(node, node.pressed, hovered);
        state.0 =
            (state.0 & !VisualState::CHECKED.0) | (u8::from(checked) * VisualState::CHECKED.0);
        let knob_color = part
            .knob_color()
            .unwrap_or_else(|| part.foreground(state, node.props.fg));
        Some(ControlPatch {
            first,
            part_rect: rect,
            track_color: Some(track_color),
            part_color: Some(knob_color),
            part_radius: None,
        })
    }

    #[cfg(feature = "output-routing")]
    #[doc(hidden)]
    pub fn apply_control_patch(&mut self, patch: ControlPatch) {
        let first = usize::from(patch.first);
        if let Some(new_color) = patch.track_color
            && let PaintCmd::FillRoundedRect { color, .. } = &mut self.cmds[first]
        {
            *color = new_color;
        }
        let index = first + 1;
        if let PaintCmd::FillRoundedRect {
            rect,
            color,
            radius,
            ..
        } = &mut self.cmds[index]
        {
            *rect = patch.part_rect;
            if let Some(new) = patch.part_color {
                *color = new;
            }
            if let Some(new) = patch.part_radius {
                *radius = new;
            }
            self.cmd_y_mask[index] = cmd_strip_mask(&self.cmds[index]);
        }
    }

    #[doc(hidden)]
    pub fn apply_slider_patch(&mut self, patch: SliderPatch) {
        for (index, next) in [
            (patch.first + 1, patch.indicator),
            (patch.first + 2, patch.knob),
        ] {
            if let PaintCmd::FillRoundedRect { rect, .. } = &mut self.cmds[index] {
                *rect = next;
                self.cmd_y_mask[index] = cmd_strip_mask(&self.cmds[index]);
            }
        }
    }
}

fn slider_parts_geometry(ctx: &BuiltinPaintCtx<'_>) -> (Rect, Rect, u32) {
    let size = ctx.node.layout_rect.size();
    let (track, _) = ctx.part.slider_track_bounds(size);
    let (kw, kh) = ctx.part.slider_knob_size(size);
    let p = &ctx.node.props;
    let fill = animated_width(
        ctx,
        track.w,
        slider_fill(
            ctx.tree.candidate_range(ctx.slot as usize, &ctx.node.props),
            p.value,
            track.w,
        ),
    );
    let x = if p.is_rtl() {
        track.w.saturating_sub(fill)
    } else {
        fill
    };
    (
        track,
        Rect::new(x as i32, ((size.height - kh) / 2) as i32, kw, kh),
        fill,
    )
}

#[allow(clippy::too_many_arguments)]
fn rounded_part(
    ctx: &BuiltinPaintCtx<'_>,
    out: &mut CmdSink<'_>,
    role: WidgetPart,
    rect: Rect,
    clip: Rect,
    span: u32,
    radius: u8,
    fallback: Option<Rgb565>,
    border_color: Option<Rgb565>,
    border_width: u8,
) -> Result<(), BuildError> {
    let (border_color, border_width) = ctx.part.part_border(role, border_color, border_width);
    let fill = ctx.part.fill(role);
    let color = match fill {
        Some(PartFill::Transparent) => None,
        Some(PartFill::Solid(c)) => Some(*c),
        _ => fallback,
    };
    if ctx.paint_part(role, rect, clip, color.unwrap_or(ctx.root_bg), 15, out)?
        == PaintOverride::Handled
    {
        return Ok(());
    }
    #[cfg(not(feature = "surfaces"))]
    let _ = span;
    #[cfg(feature = "surfaces")]
    let color = match fill {
        Some(PartFill::Gradient(gradient)) if !ctx.node.props.monochrome() => {
            out.push(PaintCmd::RampRect {
                rect,
                clip,
                gradient,
                radius: u16::from(radius),
                span,
                rtl: ctx.node.props.is_rtl(),
            })?;
            None
        }
        _ => color,
    };
    if let Some(color) = color {
        return out.push(PaintCmd::FillRoundedRect {
            rect,
            clip,
            color,
            radius,
            border_color,
            border_width,
        });
    }
    if let Some(color) = border_color
        && border_width != 0
    {
        out.push(PaintCmd::StrokeRoundedRect {
            rect,
            clip,
            color,
            radius,
            width: border_width,
        })?;
    }
    Ok(())
}

fn paint_slider_parts(
    ctx: &BuiltinPaintCtx<'_>,
    draw_track: bool,
    draw_knob: bool,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    let node = ctx.node;
    let rect = node.layout_rect;
    let clip = node.clip_rect;
    let part = ctx.part;
    if rect.is_empty() {
        return Ok(());
    }
    let (local_track, local_knob, fill_w) = slider_parts_geometry(ctx);
    let track = local_track.translate(rect.x, rect.y);
    let (track_x, track_y, track_h, usable_w) = (track.x, track.y, track.h, track.w);
    let track_bg = part
        .track_color()
        .or_else(|| node.props.bg())
        .unwrap_or(Rgb565::new(10, 20, 10));

    if draw_track && part.has_body_paint() {
        rounded_part(
            ctx,
            out,
            WidgetPart::Background,
            rect,
            clip,
            rect.w,
            node.props.radius,
            part.body_color(),
            None,
            0,
        )?;
    }
    if draw_track && usable_w > 0 {
        let track_rect = Rect::new(track_x, track_y, usable_w, track_h);
        rounded_part(
            ctx,
            out,
            WidgetPart::Track,
            track_rect,
            clip,
            usable_w,
            part.track_radius().unwrap_or((track_h / 2) as u8),
            Some(track_bg),
            part.track_border_color(),
            part.track_border_width().unwrap_or(0),
        )?;

        if fill_w > 0 {
            let ind_x = if node.props.is_rtl() {
                track_x + (usable_w.saturating_sub(fill_w)) as i32
            } else {
                track_x
            };
            let ind_rect = Rect::new(ind_x, track_y, fill_w, track_h);
            let ind_color = part.indicator_color().unwrap_or(node.props.accent);
            rounded_part(
                ctx,
                out,
                WidgetPart::Indicator,
                ind_rect,
                clip,
                usable_w,
                part.indicator_radius().unwrap_or((track_h / 2) as u8),
                Some(ind_color),
                None,
                0,
            )?;
        }
    }

    if draw_knob && !local_knob.is_empty() {
        let knob_rect = local_knob.translate(rect.x, rect.y);
        let is_editing = ctx.focus.editing && ctx.focus.focused_slot == Some(ctx.slot);
        let knob_col = part.knob_color().unwrap_or_else(|| ctx.state_fg());
        let default_border_w = part.knob_border_width().unwrap_or(1);
        rounded_part(
            ctx,
            out,
            WidgetPart::Knob,
            knob_rect,
            clip,
            knob_rect.w,
            part.knob_radius()
                .unwrap_or_else(|| 4u8.min((knob_rect.h / 2) as u8)),
            Some(knob_col),
            Some(part.knob_border_color().unwrap_or_else(|| {
                if is_editing {
                    part.focused_border().unwrap_or(node.props.focus_color)
                } else {
                    node.props.accent
                }
            })),
            part.knob_border_width()
                .unwrap_or(if is_editing { 2 } else { default_border_w }),
        )?;
    }
    Ok(())
}

fn paint_progress_bar_node(
    ctx: &BuiltinPaintCtx<'_>,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    let node = ctx.node;
    let rect = node.layout_rect;
    let clip = node.clip_rect;
    let part = ctx.part;
    if rect.is_empty() || rect.intersect(clip).is_empty() {
        return Ok(());
    }
    let track_bg = part
        .track_color()
        .or_else(|| node.props.bg())
        .unwrap_or(Rgb565::new(10, 20, 10));
    let radius = part
        .track_radius()
        .unwrap_or(node.props.radius)
        .min((rect.h / 2).min(255) as u8);
    let border_color = part
        .track_border_color()
        .or_else(|| node.props.border_color());
    let border_width = part.track_border_width().unwrap_or(node.props.border_width);
    if part.has_body_paint() {
        rounded_part(
            ctx,
            out,
            WidgetPart::Background,
            rect,
            clip,
            rect.w,
            radius,
            part.body_color(),
            None,
            0,
        )?;
    }
    let track = progress_track(node, part, border_color, border_width);
    track.paint(ctx.tree.candidate_range(ctx.slot as usize, &ctx.node.props), node.props.value,
        PixelSnap::Nearest, |w, fill| animated_width(ctx, w, fill), |layer, shape| {
            match layer {
                ProgressLayer::Track => rounded_part(ctx, out, WidgetPart::Track, shape, clip,
                    shape.w, radius, Some(track_bg), border_color, border_width),
                ProgressLayer::Indicator => {
                    let (rect, clip, radius, span) = indicator_shape(&track, shape, clip, radius, part);
                    rounded_part(ctx, out, WidgetPart::Indicator, rect, clip, span, radius,
                        Some(part.indicator_color().unwrap_or(node.props.accent)), None, 0)
                }
            }
        })?;
    Ok(())
}

/// Geometry of a progress track and its growing edge. Smooth themes snap the
/// edge to the nearest pixel; a bitmap theme lights only completed columns.
pub struct ProgressTrack {
    pub rect: Rect,
    pub inset: u32,
    pub rtl: bool,
}

#[derive(Clone, Copy)]
pub enum PixelSnap { Nearest, Floor }

#[derive(Clone, Copy)]
pub enum ProgressLayer { Track, Indicator }

impl ProgressTrack {
    pub fn inner(&self) -> Rect { self.rect.inset(self.inset, self.inset, self.inset, self.inset) }

    pub fn paint<E>(
        &self, range: NumericRange, value: i16, snap: PixelSnap, animate: impl FnOnce(u32, u32) -> u32,
        mut emit: impl FnMut(ProgressLayer, Rect) -> Result<(), E>,
    ) -> Result<(), E> {
        emit(ProgressLayer::Track, self.rect)?;
        if !self.inner().is_empty() {
            let fill = self.indicator(range, value, snap, animate);
            if !fill.is_empty() { emit(ProgressLayer::Indicator, fill)?; }
        }
        Ok(())
    }

    fn indicator(
        &self, range: NumericRange, value: i16, snap: PixelSnap,
        animate: impl FnOnce(u32, u32) -> u32,
    ) -> Rect {
        let inner = self.inner();
        let span = i32::from(range.max) - i32::from(range.min);
        let filled = if span <= 0 { inner.w } else {
            let value = i32::from(value.clamp(range.min, range.max)) - i32::from(range.min);
            let bias = if matches!(snap, PixelSnap::Nearest) { span as u32 / 2 } else { 0 };
            let span = span as u32;
            let value = value as u32;
            // A numeric range spans at most 65535 steps. The fractional
            // numerator fits in u32 even for the largest representable width.
            inner.w / span * value + ((inner.w % span) * value + bias) / span
        };
        let w = animate(inner.w, filled);
        let dx = if self.rtl { inner.w.saturating_sub(w) } else { 0 };
        Rect::new((i64::from(inner.x) + i64::from(dx)).min(i64::from(i32::MAX)) as i32,
            inner.y, w, inner.h)
    }
}

fn progress_track(
    node: &RetainedNode, part: &ResolvedParts, border_color: Option<Rgb565>, border_width: u8,
) -> ProgressTrack {
    let inset = part.indicator_inset().map(u32::from).unwrap_or_else(|| {
        if border_color.is_some() { u32::from(border_width) } else { 0 }
    });
    ProgressTrack { rect: node.layout_rect, inset, rtl: node.props.is_rtl() }
}

fn indicator_shape(track: &ProgressTrack, fill: Rect, clip: Rect, radius: u8, part: &ResolvedParts)
    -> (Rect, Rect, u8, u32)
{
    let inner = track.inner();
    let radius = part.indicator_radius().unwrap_or_else(|| radius.saturating_sub(track.inset as u8))
        .min((fill.h / 2).min(255) as u8)
        .min((fill.w / 2).min(255) as u8);
    (fill, clip.intersect(inner), radius, inner.w)
}


fn emit_path_stroke(
    out: &mut CmdSink<'_>,
    path: &'static crate::path::Path<'static>,
    rule: crate::path::FillRule,
    rect: Rect,
    clip: Rect,
    width: u8,
    color: Rgb565,
) -> Result<(), BuildError> {
    if width <= 7 {
        return out.push(PaintCmd::PathRing {
            rule,
            outer: 0,
            inner: -(width as i8),
            color,
            path,
            rect,
            clip,
        });
    }
    let units = (u32::from(width) * 1024)
        .div_ceil(rect.w.min(rect.h).max(1))
        .min(u32::from(u16::MAX)) as u16;
    out.push(PaintCmd::StaticPath {
        rect,
        clip,
        path,
        color,
        paint: crate::path::PathPaint::Stroke(units),
        alpha: 15,
    })
}

#[inline]
fn resolve_press_alpha(
    node: &RetainedNode,
    press_depth: crate::effects::PressDepth,
    anims: &AnimPool,
) -> u8 {
    if !press_depth.is_enabled() {
        return 0;
    }
    if press_depth.duration_ms() == 0 {
        if node.pressed { 15 } else { 0 }
    } else {
        anims
            .cached_value(node.key, AnimProp::PressDepth)
            .unwrap_or(if node.pressed { 15 } else { 0 }) as u8
    }
}

#[inline]
fn scale_shadow_with_layer(
    mut shadow: crate::effects::Shadow,
    layer: Option<crate::effects::Layer>,
) -> (crate::effects::Shadow, crate::effects::Projection) {
    let projection = layer.map_or(crate::effects::Projection(0), |l| {
        let scaled = (u16::from(shadow.alpha()) * u16::from(l.opacity) / 15) as u8;
        shadow.opacity = (shadow.opacity & crate::effects::Shadow::DITHER_BIT) | scaled;
        l.projection
    });
    (shadow, projection)
}

fn push_shadow_cmd(
    out: &mut CmdSink<'_>,
    outline: crate::composition::Outline,
    rect: Rect,
    base_radius: u8,
    clip: Rect,
    shadow: crate::effects::Shadow,
    projection: crate::effects::Projection,
) -> Result<(), BuildError> {
    if !rect.is_empty() && shadow.bounds(rect).intersects(clip) && shadow.alpha() > 0 {
        if let crate::composition::Outline::Path(path, rule) = outline {
            out.push(PaintCmd::OutlineShadow {
                rule,
                path,
                rect,
                clip,
                shadow,
            })?;
        } else {
            let (rect, radius) = outline.bounds_and_radius(rect, base_radius);
            if let Ok(radius) = u8::try_from(radius) {
                out.push(PaintCmd::Shadow {
                    rect,
                    clip,
                    shadow,
                    projection,
                    radius,
                })?;
            } else {
                // Projected circles and capsules use the layer compositor above.
                out.push(PaintCmd::WideRoundShadow {
                    rect,
                    clip,
                    shadow,
                    radius,
                })?;
            }
        }
    }
    Ok(())
}
fn emit_focus_outline(
    style: &crate::effects::SurfaceStyle,
    node: &RetainedNode,
    part: &ResolvedParts,
    anims: &AnimPool,
    screen: Rect,
    editing: bool,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    let ring = node.props.focus_ring();
    if !ring.enabled
        || part.focus_width() == Some(0)
        || style.layer().is_some_and(|l| l.opacity == 0)
    {
        return Ok(());
    }
    let rect = node.layout_rect;
    let ring_clip = node.clip_rect.intersect(screen);
    if !rect.intersect(ring_clip).is_empty() {
        let width = part.focus_width().unwrap_or(ring.width).clamp(1, 3);
        let geometry = match node.props.geometry.map(|g| g.focus) {
            Some(crate::composition::FocusTarget::Part(_)) => {
                node.focus_outline(part, style, ring_clip)
            }
            _ => {
                let sil = resolve_node_silhouette(node, style.composition, part, anims, true);
                let eff_clip = if style.layer().is_some_and(|l| l.projection.0 != 0) {
                    ring_clip.intersect(node.layout_rect)
                } else {
                    ring_clip
                };
                crate::composition::FocusOutline::resolve_with_radii(
                    sil.outline,
                    node.layout_rect,
                    sil.radius.min(255) as u8,
                    sil.corners,
                    sil.smooth,
                    ring,
                    eff_clip,
                )
            }
        };
        if geometry.body.is_empty() {
            return Ok(());
        }
        let ring_rect = geometry.bounds;
        let ring_radius = geometry.radius.min(255) as u8;
        let ring_col = part.focused_border().unwrap_or(node.props.focus_color);
        let solid_ring_fill = node.props.bg() == Some(ring_col)
            || (node.kind == NodeKind::Tab
                && node.props.checked()
                && part.indicator_layout().shape == crate::part_style::IndicatorShape::Invert);
        let stroke_width = if part.focus_width().is_some() {
            width
        } else if solid_ring_fill && geometry.outer == 0 {
            1
        } else if !solid_ring_fill
            && geometry.outer == 0
            && ring.offset > 0
            && width == 1
            && ring_rect.w >= 8
            && ring_rect.h >= 8
        {
            2
        } else {
            width
        };
        let need_contrast_moat = !editing
            && solid_ring_fill
            && (geometry.outer == 0 || width == 1)
            && ring_rect.w >= 8
            && ring_rect.h >= 8;
        let root_bg = out.root_bg();
        let contrast_col = if root_bg != ring_col {
            root_bg
        } else if node.props.fg != ring_col {
            node.props.fg
        } else {
            crate::geometry::u16_to_rgb565(crate::geometry::rgb565_to_u16(ring_col) ^ 0xFFFF)
        };
        if let crate::composition::Outline::Path(path, rule) = geometry.shape {
            let outer = geometry.outer as i8;
            let stroke = |outer: i8, width: u8, color| PaintCmd::PathRing {
                path,
                rule,
                rect: geometry.body,
                clip: ring_clip,
                outer,
                inner: outer - width as i8,
                color,
            };
            out.push(stroke(outer, stroke_width, ring_col))?;
            if need_contrast_moat {
                out.push(stroke(outer - stroke_width as i8, 1, contrast_col))?;
            } else if editing {
                out.push(stroke(outer - 1, 1, node.props.accent))?;
            }
            return Ok(());
        }
        if geometry.radius > 255 && geometry.corners.is_none() && !geometry.smooth {
            out.push(PaintCmd::WideRound {
                rect: ring_rect,
                clip: ring_clip,
                radius: geometry.radius,
                width: stroke_width,
                color: ring_col,
                alpha: 15,
            })?;
            if need_contrast_moat {
                let sw = u32::from(stroke_width);
                out.push(PaintCmd::WideRound {
                    rect: ring_rect.inset(sw, sw, sw, sw),
                    clip: ring_clip,
                    radius: geometry.radius.saturating_sub(sw),
                    width: 1,
                    color: contrast_col,
                    alpha: 15,
                })?;
            } else if editing {
                out.push(PaintCmd::WideRound {
                    rect: ring_rect.inset(1, 1, 1, 1),
                    clip: ring_clip,
                    radius: geometry.radius - 1,
                    width: 1,
                    color: node.props.accent,
                    alpha: 15,
                })?;
            }
            return Ok(());
        }
        #[cfg(feature = "surfaces")]
        if (geometry.corners.is_some() || geometry.smooth) && ring_radius != 0 {
            let cr = geometry
                .corners
                .unwrap_or(crate::composition::CornerRadii::uniform(ring_radius));
            out.push(PaintCmd::SmoothRoundedRect {
                rect: ring_rect,
                clip: ring_clip,
                fill: None,
                border_color: Some(ring_col),
                radii: cr.to_array(),
                border_width: stroke_width,
                smooth: geometry.smooth,
                alpha: 15,
            })?;
            if need_contrast_moat {
                let sw = u32::from(stroke_width);
                out.push(PaintCmd::SmoothRoundedRect {
                    rect: ring_rect.inset(sw, sw, sw, sw),
                    clip: ring_clip,
                    fill: None,
                    border_color: Some(contrast_col),
                    radii: cr.inset(stroke_width).to_array(),
                    border_width: 1,
                    smooth: geometry.smooth,
                    alpha: 15,
                })?;
            } else if editing {
                out.push(PaintCmd::SmoothRoundedRect {
                    rect: ring_rect.inset(1, 1, 1, 1),
                    clip: ring_clip,
                    fill: None,
                    border_color: Some(node.props.accent),
                    radii: cr.inset(1).to_array(),
                    border_width: 1,
                    smooth: geometry.smooth,
                    alpha: 15,
                })?;
            }
            return Ok(());
        }
        if ring_radius != 0 {
            out.push(PaintCmd::StrokeRoundedRect {
                rect: ring_rect,
                clip: ring_clip,
                color: ring_col,
                width: stroke_width,
                radius: ring_radius,
            })?;
        } else {
            out.push(PaintCmd::StrokeRect {
                rect: ring_rect,
                clip: ring_clip,
                color: ring_col,
                width: stroke_width,
            })?;
        }
        if need_contrast_moat {
            let sw = u32::from(stroke_width);
            let inner_rect = ring_rect.inset(sw, sw, sw, sw);
            if ring_radius != 0 {
                out.push(PaintCmd::StrokeRoundedRect {
                    rect: inner_rect,
                    clip: ring_clip,
                    color: contrast_col,
                    width: 1,
                    radius: ring_radius.saturating_sub(stroke_width),
                })?;
            } else {
                out.push(PaintCmd::StrokeRect {
                    rect: inner_rect,
                    clip: ring_clip,
                    color: contrast_col,
                    width: 1,
                })?;
            }
        } else if editing {
            let inner_rect = ring_rect.inset(1, 1, 1, 1);
            if ring_radius != 0 {
                out.push(PaintCmd::StrokeRoundedRect {
                    rect: inner_rect,
                    clip: ring_clip,
                    color: node.props.accent,
                    width: 1,
                    radius: ring_radius.saturating_sub(1),
                })?;
            } else {
                out.push(PaintCmd::StrokeRect {
                    rect: inner_rect,
                    clip: ring_clip,
                    color: node.props.accent,
                    width: 1,
                })?;
            }
        }
    }
    Ok(())
}

fn emit_box_bg_and_border(
    ctx: &BuiltinPaintCtx<'_>,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    emit_box_fill(ctx, ctx.state_bg(), out)
}
fn emit_box_fill(
    ctx: &BuiltinPaintCtx<'_>,
    bg: Option<Rgb565>,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    if ctx.paint_part(
        crate::part_style::WidgetPart::Background,
        ctx.node.layout_rect,
        ctx.node.clip_rect,
        bg.unwrap_or(ctx.root_bg),
        if bg.is_some() { 15 } else { 0 },
        out,
    )? == PaintOverride::Handled
    {
        return Ok(());
    }
    emit_surface(
        ctx.node,
        ctx.composition,
        ctx.part,
        bg,
        ctx.anims,
        ctx.state.focused,
        out,
    )
}
#[cfg(feature = "surfaces")]
fn lerp_corner_radii(
    a: crate::composition::CornerRadii,
    b: crate::composition::CornerRadii,
    t: i32,
) -> crate::composition::CornerRadii {
    let t = t.clamp(0, ANIM_SCALE);
    let lerp = |x: u8, y: u8| -> u8 {
        let xi = i32::from(x);
        let yi = i32::from(y);
        ((xi * (ANIM_SCALE - t) + yi * t + ANIM_SCALE / 2) / ANIM_SCALE) as u8
    };
    crate::composition::CornerRadii {
        top_left: lerp(a.top_left, b.top_left),
        top_right: lerp(a.top_right, b.top_right),
        bottom_right: lerp(a.bottom_right, b.bottom_right),
        bottom_left: lerp(a.bottom_left, b.bottom_left),
    }
}
#[cfg(feature = "interactions")]
#[inline]
fn node_hover_origin(
    tree: &RetainedTree,
    focus: PaintFocusInfo,
    slot: u16,
    node: &RetainedNode,
    rect: Rect,
) -> Option<Point> {
    let prox_r = tree.layout_extras.proximity_hover(usize::from(slot));
    if prox_r == 0 {
        return None;
    }
    focus
        .hover_pos
        .and_then(|gp| tree.local_point(slot, gp))
        .filter(|&lp| {
            node.layout_rect
                .expand(u32::from(prox_r))
                .contains_point(lp)
        })
        .map(|lp| Point::new(lp.x - rect.x, lp.y - rect.y))
}
fn resolve_node_radii(
    node: &RetainedNode,
    part: &ResolvedParts,
    outline: crate::composition::Outline,
    bounds: Rect,
    base_radius: u32,
    anims: &AnimPool,
    is_focused_ring: bool,
) -> (u32, Option<crate::composition::CornerRadii>) {
    #[cfg(not(feature = "surfaces"))]
    {
        let _ = (node, anims, is_focused_ring);
        if let Some(corners) = part.corner_radii() {
            return (
                u32::from(corners.max()).min(bounds.w.min(bounds.h) / 2),
                None,
            );
        }
        if let crate::composition::Outline::Corners(r) = outline {
            let max_r = (bounds.w.min(bounds.h) / 2).min(255);
            return (u32::from(r.max()).min(max_r), Some(r));
        }
        (base_radius, None)
    }
    #[cfg(feature = "surfaces")]
    {
        let geom_corners = match outline {
            crate::composition::Outline::Corners(r) => Some(r),
            _ => None,
        };
        let base_explicit = part.corner_radii().or(geom_corners);
        if part.checked_radii().is_none() && part.pressed_radii().is_none() {
            return (base_radius, base_explicit);
        }
        let max_r = (bounds.w.min(bounds.h) / 2).min(255) as u8;
        let base_u8 = base_radius.min(u32::from(max_r)) as u8;
        let mut cur = base_explicit.unwrap_or(crate::composition::CornerRadii::uniform(base_u8));
        let mask_seam = |mut target: crate::composition::CornerRadii| {
            if part.corner_radii().is_none()
                && let Some(gc) = geom_corners
            {
                if gc.top_left == 0 {
                    target.top_left = 0;
                }
                if gc.top_right == 0 {
                    target.top_right = 0;
                }
                if gc.bottom_right == 0 {
                    target.bottom_right = 0;
                }
                if gc.bottom_left == 0 {
                    target.bottom_left = 0;
                }
            }
            target
        };
        if let Some(cr) = part.checked_radii()
            && !part.higher_body_radius_than(VisualState::CHECKED)
        {
            let t = node.state_progress_for(
                crate::view::MotionState::Checked,
                is_focused_ring,
                anims,
                || NumericRange::DEFAULT,
            );
            if t > 0 {
                cur = lerp_corner_radii(cur, mask_seam(cr), t);
            }
        }
        if let Some(pr) = part.pressed_radii()
            && !part.higher_body_radius_than(VisualState::PRESSED)
        {
            let t = node.state_progress_for(
                crate::view::MotionState::Pressed,
                is_focused_ring,
                anims,
                || NumericRange::DEFAULT,
            );
            if t > 0 {
                cur = lerp_corner_radii(cur, mask_seam(pr), t);
            }
        }
        let uniform = cur.top_left == cur.top_right
            && cur.top_right == cur.bottom_right
            && cur.bottom_right == cur.bottom_left;
        if uniform && base_explicit.is_none() && !node.props.smooth_corners() {
            (u32::from(cur.top_left).min(u32::from(max_r)), None)
        } else {
            (u32::from(cur.max()).min(u32::from(max_r)), Some(cur))
        }
    }
}

pub(super) fn resolve_node_silhouette(
    node: &RetainedNode,
    composition: Option<&crate::composition::SurfaceComposition>,
    part: &ResolvedParts,
    anims: &AnimPool,
    is_focused_ring: bool,
) -> crate::composition::BodySilhouette {
    let outline = crate::composition::body_outline(node.props.geometry, composition);
    let (bounds, base_radius) = outline.bounds_and_radius(node.layout_rect, node.props.radius);
    let (radius, corners) = resolve_node_radii(
        node,
        part,
        outline,
        bounds,
        base_radius,
        anims,
        is_focused_ring,
    );
    let smooth = node.props.smooth_corners()
        || matches!(
            outline,
            crate::composition::Outline::SmoothSurface
                | crate::composition::Outline::SmoothRounded(_)
        );
    crate::composition::BodySilhouette {
        bounds,
        outline,
        radius,
        corners,
        smooth,
    }
}

pub(super) fn emit_silhouette_overlay(
    out: &mut CmdSink<'_>,
    sil: crate::composition::BodySilhouette,
    rect: Rect,
    clip: Rect,
    color: Rgb565,
    alpha: u8,
) -> Result<(), BuildError> {
    if alpha == 0 || !rect.intersects(clip) {
        return Ok(());
    }
    if let crate::composition::Outline::Path(path, rule) = sil.outline {
        return out.push(PaintCmd::StaticPath {
            rect,
            clip,
            path,
            paint: crate::path::PathPaint::Fill(rule),
            color,
            alpha,
        });
    }
    #[cfg(feature = "surfaces")]
    if sil.corners.is_some() || sil.smooth || (sil.radius > 0 && sil.radius <= 255) {
        return out.push(PaintCmd::SmoothRoundedRect {
            rect,
            clip,
            fill: Some(color),
            border_color: None,
            radii: sil.effective_corners().to_array(),
            border_width: 0,
            smooth: sil.smooth,
            alpha,
        });
    }
    if sil.radius > 255 {
        return out.push(PaintCmd::WideRound {
            rect,
            clip,
            radius: sil.radius,
            width: 0,
            color,
            alpha,
        });
    }
    let r = sil.radius as u8;
    if r > 0 {
        out.push(PaintCmd::RoundedOverlay {
            rect,
            clip,
            color,
            alpha,
            radius: r,
        })
    } else {
        let eff = rect.intersect(clip);
        if eff.is_empty() {
            Ok(())
        } else {
            out.push(PaintCmd::Overlay {
                rect: eff,
                clip,
                color,
                alpha,
            })
        }
    }
}

pub(super) fn emit_silhouette_surface(
    out: &mut CmdSink<'_>,
    sil: crate::composition::BodySilhouette,
    rect: Rect,
    clip: Rect,
    bg: Option<Rgb565>,
    border_color: Option<Rgb565>,
    border_width: u8,
) -> Result<(), BuildError> {
    if !rect.intersects(clip) {
        return Ok(());
    }
    if let crate::composition::Outline::Path(path, rule) = sil.outline {
        if let Some(color) = bg {
            out.push(PaintCmd::StaticPath {
                rect,
                clip,
                path,
                paint: crate::path::PathPaint::Fill(rule),
                color,
                alpha: 15,
            })?;
        }
        if let Some(color) = border_color
            && border_width > 0
        {
            emit_path_stroke(out, path, rule, rect, clip, border_width, color)?;
        }
        return Ok(());
    }
    #[cfg(feature = "surfaces")]
    if sil.corners.is_some() || sil.smooth {
        return out.push(PaintCmd::SmoothRoundedRect {
            rect,
            clip,
            fill: bg,
            border_color,
            radii: sil.effective_corners().to_array(),
            border_width,
            smooth: sil.smooth,
            alpha: 15,
        });
    }
    if sil.radius > 255 {
        if let Some(color) = bg {
            out.push(PaintCmd::WideRound {
                rect,
                clip,
                radius: sil.radius,
                width: 0,
                color,
                alpha: 15,
            })?;
        }
        if let Some(color) = border_color
            && border_width > 0
        {
            out.push(PaintCmd::WideRound {
                rect,
                clip,
                radius: sil.radius,
                width: border_width,
                color,
                alpha: 15,
            })?;
        }
        return Ok(());
    }
    let radius = sil.radius as u8;
    if let Some(color) = bg {
        if radius > 0 || (border_color.is_some() && border_width > 0) {
            out.push(PaintCmd::FillRoundedRect {
                rect,
                clip,
                color,
                radius,
                border_color,
                border_width,
            })?;
        } else {
            let eff = rect.intersect(clip);
            if !eff.is_empty() {
                out.push(PaintCmd::FillRect {
                    rect: eff,
                    clip,
                    color,
                })?;
            }
        }
    } else if let Some(bc) = border_color
        && border_width > 0
    {
        if radius > 0 {
            out.push(PaintCmd::StrokeRoundedRect {
                rect,
                clip,
                color: bc,
                width: border_width,
                radius,
            })?;
        } else {
            out.push(PaintCmd::StrokeRect {
                rect,
                clip,
                color: bc,
                width: border_width,
            })?;
        }
    }
    Ok(())
}

pub(super) fn emit_surface(
    node: &RetainedNode,
    composition: Option<&crate::composition::SurfaceComposition>,
    part: &ResolvedParts,
    bg: Option<Rgb565>,
    anims: &AnimPool,
    is_focused_ring: bool,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    let (border_color, border_width) = part.part_border(
        WidgetPart::Background,
        node.props.border_color(),
        node.props.border_width,
    );
    let clip = node.clip_rect;
    if !node.layout_rect.intersects(clip) {
        return Ok(());
    }
    let sil = resolve_node_silhouette(node, composition, part, anims, is_focused_ring);
    let rect = sil.bounds;
    if !rect.intersects(clip) {
        return Ok(());
    }
    #[cfg(feature = "surfaces")]
    let bg = match part.fill(WidgetPart::Background) {
        Some(PartFill::Solid(c)) => Some(*c),
        Some(PartFill::Transparent) => None,
        Some(PartFill::Gradient(gradient)) if !node.props.monochrome() => {
            let command = match sil.outline {
                crate::composition::Outline::Path(_, _)
                    if composition.is_some_and(|c| c.clip_content) =>
                {
                    PaintCmd::RampRect {
                        rect,
                        clip,
                        gradient,
                        radius: 0,
                        span: rect.w,
                        rtl: false,
                    }
                }
                crate::composition::Outline::Path(path, rule) => PaintCmd::RampPath {
                    path,
                    rule,
                    rect,
                    clip: crate::geometry::CompactRect::from_rect(clip),
                    gradient,
                },
                _ if sil.corners.is_some() || sil.smooth => PaintCmd::RampCorners {
                    rect,
                    clip,
                    gradient,
                    smooth: sil.smooth,
                    radii: sil.effective_corners().to_array(),
                },
                _ => PaintCmd::RampRect {
                    rect,
                    clip,
                    gradient,
                    radius: sil.radius.min(u32::from(u16::MAX)) as u16,
                    span: rect.w,
                    rtl: false,
                },
            };
            out.push(command)?;
            if border_width == 0 || border_color.is_none() {
                return Ok(());
            }
            None
        }
        _ => bg,
    };
    if let crate::composition::Outline::Path(path, rule) = sil.outline {
        if let Some(color) = bg {
            if composition.is_some_and(|c| c.clip_content) {
                out.push(PaintCmd::FillRect { rect, clip, color })?
            } else {
                out.push(PaintCmd::StaticPath {
                    rect,
                    clip,
                    path,
                    paint: crate::path::PathPaint::Fill(rule),
                    color,
                    alpha: 15,
                })?
            }
        }
        if let Some(color) = border_color
            && border_width > 0
        {
            emit_path_stroke(out, path, rule, rect, clip, border_width, color)?;
        }
        return Ok(());
    }
    #[cfg(feature = "surfaces")]
    if sil.corners.is_some() || sil.smooth {
        out.push(PaintCmd::SmoothRoundedRect {
            rect,
            clip,
            fill: bg,
            border_color: border_color,
            radii: sil.effective_corners().to_array(),
            border_width: border_width,
            smooth: sil.smooth,
            alpha: 15,
        })?;
        return Ok(());
    }
    if sil.radius > 255 {
        if let Some(color) = bg {
            out.push(PaintCmd::WideRound {
                rect,
                clip,
                radius: sil.radius,
                width: 0,
                color,
                alpha: 15,
            })?;
        }
        if let Some(color) = border_color
            && border_width > 0
        {
            out.push(PaintCmd::WideRound {
                rect,
                clip,
                radius: sil.radius,
                width: border_width,
                color,
                alpha: 15,
            })?;
        }
        return Ok(());
    }
    let radius = sil.radius as u8;
    if let Some(color) = bg {
        if radius > 0 || (border_color.is_some() && border_width > 0) {
            out.push(PaintCmd::FillRoundedRect {
                rect,
                clip,
                color,
                radius,
                border_color: border_color,
                border_width: border_width,
            })?;
        } else {
            out.push(PaintCmd::FillRect { rect, clip, color })?;
        }
    } else if let Some(bc) = border_color
        && border_width > 0
    {
        if radius > 0 {
            out.push(PaintCmd::StrokeRoundedRect {
                rect,
                clip,
                color: bc,
                width: border_width,
                radius,
            })?;
        } else {
            out.push(PaintCmd::StrokeRect {
                rect,
                clip,
                color: bc,
                width: border_width,
            })?;
        }
    }
    Ok(())
}

fn apply_press_feedback(
    color: Rgb565,
    accent: Rgb565,
    feedback: crate::view::PressFeedback,
) -> Rgb565 {
    match feedback {
        crate::view::PressFeedback::Default => darken_or_mix(color, 3),
        crate::view::PressFeedback::None => color,
        crate::view::PressFeedback::Darken(a) => {
            blend_rgb565_scale(color, Rgb565::new(0, 0, 0), i32::from(a.min(15)), 15)
        }
        crate::view::PressFeedback::Lighten(a) => {
            blend_rgb565_scale(color, Rgb565::new(31, 63, 31), i32::from(a.min(15)), 15)
        }
        crate::view::PressFeedback::AccentTint(a) => {
            blend_rgb565_scale(color, accent, i32::from(a.min(15)), 15)
        }
    }
}

fn darken_or_mix(color: Rgb565, amount: u16) -> Rgb565 {
    use embedded_graphics_core::pixelcolor::{IntoStorage, raw::RawU16};
    let raw = color.into_storage();
    let r = ((raw >> 11) & 0x1F).saturating_sub(amount);
    let g = ((raw >> 5) & 0x3F).saturating_sub(amount * 2);
    let b = (raw & 0x1F).saturating_sub(amount);
    Rgb565::from(RawU16::new((r << 11) | (g << 5) | b))
}

pub fn blend_rgb565_scale(bg: Rgb565, fg: Rgb565, num: i32, den: i32) -> Rgb565 {
    use embedded_graphics_core::pixelcolor::{IntoStorage, raw::RawU16};
    if num <= 0 {
        return bg;
    }
    if num >= den {
        return fg;
    }
    let b = bg.into_storage() as i32;
    let f = fg.into_storage() as i32;
    let inv = den - num;

    let br = (b >> 11) & 0x1F;
    let bg_c = (b >> 5) & 0x3F;
    let bb = b & 0x1F;

    let fr = (f >> 11) & 0x1F;
    let fg_c = (f >> 5) & 0x3F;
    let fb = f & 0x1F;

    let rr = (fr * num + br * inv + den / 2) / den;
    let rg = (fg_c * num + bg_c * inv + den / 2) / den;
    let rb = (fb * num + bb * inv + den / 2) / den;

    Rgb565::from(RawU16::new(
        ((rr as u16) << 11) | ((rg as u16) << 5) | (rb as u16),
    ))
}
