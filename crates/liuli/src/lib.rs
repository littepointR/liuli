#![no_std]
#![forbid(unsafe_code)]

pub mod engine;
mod properties;
mod scroll;
pub mod storage;
#[cfg(feature = "complex-text")]
pub use liuli_enhanced as enhanced;

pub use liuli_core as core;
pub use liuli_core::component;
#[cfg(feature = "output-routing")]
pub use liuli_core::output::page_widget;
pub use liuli_core::scene;
pub use liuli_render as render;
pub use liuli_text as text;

pub use engine::{Engine, InitialFocusRing, TextOwner};
pub use storage::Storage;

pub mod prelude {
    pub use embedded_graphics_core::geometry::{Point, Size};
    pub use embedded_graphics_core::pixelcolor::{PixelColor, Rgb565};
    pub use embedded_graphics_core::primitives::Rectangle;
    #[cfg(feature = "output-routing")]
    pub use liuli_core::scene::{ActionRoute, Fragment};
    pub use liuli_core::scene::{Properties, Scene, layout, property_scene, scene};
    #[cfg(feature = "output-routing")]
    pub use liuli_core::view::FixedPage;
    pub use liuli_core::view::LayoutContext;
    #[cfg(feature = "output-routing")]
    pub use liuli_core::{
        fixed_page, layout_inputs, output,
        output::{
            LayoutInputs, LeafUpdate, Output, OutputValues, OutputView, Palette, ScalarKey, Source,
            SourceValue,
        },
        output_pages, output_sources, page, text_output,
    };
    #[cfg(feature = "scroll-copy")]
    pub use liuli_render::scroll_copy::{ScrollCopyCost, ScrollHistory};

    pub use liuli_core::animation::{
        Animation, CubicBezier, Curve, DualCurve, HeroTransition, Keyframe, Keyframes, Playback,
        Presence, PresencePhase, Repeat, SpringConfig, SpringDetents, StyleCurve, Timing,
    };
    pub use liuli_core::bitmap::{
        Bitmap, BitmapView, ImageCrop, ImageFit, L565_FLAG_ALPHA4, L565_FLAG_CHROMA_KEY,
        L565_FLAG_INDEXED4, L565_FLAG_INDEXED8, L565_FLAG_MASK_A4, L565_FLAG_RLE,
    };
    pub use liuli_core::capacity::{
        BuildError, DEFAULT_BAND_HEIGHT, DispatchError, FrameMetrics, LayoutError, MAX_ANIMATIONS,
        MAX_COMMANDS, MAX_DAMAGE, MAX_DEPTH, MAX_MODALS, MAX_NODES, MAX_SPARKLINE_SAMPLES,
        MAX_SPARKLINES, MAX_TEXT_BYTES, NodeMask, PresentError, PresentStatus, TimeError,
        TransactionError,
    };
    pub use liuli_core::color::{
        Gray8, Hsl, Hsv, PixelFormat, Rgb888, Rgba8888, contrast_ratio_x10, darken_rgb565,
        gray8_to_rgb565, hsl_to_rgb565, hsl_to_rgb888, hsv_to_rgb565, hsv_to_rgb888, invert_rgb565,
        lighten_rgb565, mix_rgb565, parse_hex_str, relative_luminance_scaled, rgb565_from_hex,
        rgb565_swap_rb, rgb565_to_gray8, rgb565_to_rgb888, rgb565_u16_to_abgr8888,
        rgb565_u16_to_argb8888, rgb565_u16_to_rgb666_bytes, rgb565_u16_to_rgb888, rgb888_from_hex,
        rgb888_to_gray8, rgb888_to_hsl, rgb888_to_hsv, rgb888_to_rgb565_round,
        rgb888_to_rgb565_trunc,
    };
    pub use liuli_core::composition::{
        BodySilhouette, CornerRadii, FocusPart, FocusTarget, HitArea, Mask, Outline, PartBounds,
        ShadowSource, SurfaceComposition, WidgetGeometry,
    };
    pub use liuli_core::damage::{DamageSet, PresentCost, RepairCost};
    pub use liuli_core::dither::{
        DitherMode, bayer_4x4, gray8_to_gray4_dithered, gray8_to_mono1_dithered,
        rgb565_lerp_dithered, rgb888_to_rgb565_dithered,
    };
    pub use liuli_core::effects::{
        Layer, LayerBlend, PressDepth, Projection, Shadow, SurfaceStyle,
    };
    pub use liuli_core::fill::{Gradient, GradientDirection, PartFill};
    pub use liuli_core::focus::ScrollPhase;
    pub use liuli_core::focus::hit_test_interactive;
    pub use liuli_core::geometry::{Rect, Rotation, rgb565_to_u16, u16_to_rgb565};
    #[cfg(feature = "responsive-grid")]
    pub use liuli_core::grid::GridBreakpoint;
    #[cfg(feature = "grid-tracks")]
    pub use liuli_core::grid::{GridCell, GridTemplate, GridTrack, MAX_GRID_TRACKS};
    pub use liuli_core::i18n::{
        LocaleId, LocaleTable, PluralForm, TemplateDisplay, TextKey, format_template,
        locale_layout_dir, plural_ar, plural_cjk, plural_en, plural_for_locale, plural_fr,
        plural_slavic,
    };
    pub use liuli_core::input::TextInput;
    pub use liuli_core::input::{
        ActionKind, EdgeMask, GesturePhase, HoldKey, InputProfile, InputSpec, NavDir,
        PointerCaptureMode, PointerEvent, PointerId, PointerPhase, RawInput, RotaryDetent,
        SingleButton, SingleButtonConfig, TouchPoint, TouchTracker, TransformGesture, UiAction,
        map_linear_x_value,
    };
    pub use liuli_core::layout::{
        TextMeasureSpec, VirtualRange, caret_hit_with_padding, compute_virtual_range,
        ensure_caret_visible_scroll, intrinsic_text_height,
    };
    pub use liuli_core::paint::{
        GRADIENT_DIAGONAL, GRADIENT_HORIZONTAL, GRADIENT_VERTICAL, INVERT_ALPHA, PaintOverride,
        PaintState, SceneResources, SliceSceneResources, TextId, WidgetCanvas,
    };
    #[cfg(feature = "part-painters")]
    pub use liuli_core::paint::{IconPainter, PaintPart, PartPainter};
    pub use liuli_core::part_style::WidgetBehavior;
    pub use liuli_core::part_style::{
        AnchorPlacement, AnchorSpec, AspectRatio, IconPosition, IndicatorLayout, IndicatorMotion,
        IndicatorShape, IndicatorSpan, LayoutExtra, LayoutMotion, PartMetrics, PartStyle, Parts,
        ProgressBar, ResolvedParts, Row, ScaleParts, Scrollbar, Sparkline, Tab, TextField, Toggle,
        VisualState, WidgetPart,
    };
    pub use liuli_core::parts::{PartId, PartMap, PartRect, PartSlots, WidgetParts};
    pub use liuli_core::path::{FillRule, Path, PathPaint, PathVerb, PreparedPath};
    #[cfg(feature = "output-routing")]
    pub use liuli_core::props::FixedLeaf;
    pub use liuli_core::props::{
        Button, Column, Label, LabelVariant, PageControl, PageTheme, Props, Root, Slider,
    };
    pub use liuli_core::time::{
        AnimProp, ClockTracker, Easing, InstantMs, MAX_REPEAT_STEPS_PER_ADVANCE, MonotonicClock32,
        NextWakeup, REPEAT_DELAY_MS, REPEAT_PERIOD_MS, ScrollPhysics, Tween,
    };
    #[cfg(feature = "page-transitions")]
    pub use liuli_core::view::{ActiveTransition, DualTransitionStyle, PageToken};
    pub use liuli_core::view::{
        Align, App, Change, Children, EdgeInsets, EllipsisMode, FocusRingStyle, FocusScope, FontId,
        IconKind, Justify, Key, LayoutDir, Length, MotionState, NodeKind, NodeProps, OverlayPolicy,
        PageRestore, PaintMode, PressFeedback, SampleRing, ScrollAxis, ScrollPolicy, ScrollUpdate,
        StackAlign, StateMotion, StateMotionMask, StoredProps, SubpixelOrder, TextAlign, TextGamma,
        TextRef, TextStyleFlags, ViewBuilder, WrapMode,
    };
    #[cfg(feature = "complex-text")]
    pub use liuli_enhanced::ShapedFontSet;
    pub use liuli_render::{
        AlignedBand, AlignedBand4, AlignedBand8, AlignedBand16, AlignedBand64, BandMeta, BandSlot,
        BufferTooSmall, ByteOrder, ByteWindowBus, ByteWindowSink, CACHE_LINE_BYTES, DisplaySink,
        DmaCacheOps, DmaCoordinator, DmaSink, DrawAccel, EgDisplaySink, FrameError, FreeBand,
        InFlightBand, NoCacheOps, PixelArgb8888, PixelRgb565, PollOutcome,
        RECOMMENDED_SPI_CHUNK_BYTES, RECOMMENDED_WIRE_CHUNK_BYTES, ReadyBand, RenderFrame,
        RotatedDisplaySink, SealError, SoftAccel, SpiWindowBus, SpiWindowTarget, StartOutcome,
        StoredBitmap, StoredBitmapError, SurfacePixel, TeError, TeGate, TeMode, TeWait,
        TypedBandTarget, byte_order_to_pixel_format, encode_rgb565, encode_rgb565_in_place,
        encode_rgb565_row, encode_rgb565_words, render_band_with_accel,
    };
    #[cfg(feature = "drivers")]
    pub use liuli_render::{
        Cst816Decoder, DisplayCmdBus, EpdRefreshMode, Ft3168Decoder, Gc9a01, Gt911Decoder, Ili9341,
        Ili9488, InitCommand, PagedMonoSink, PanelConfig, Rm67162, Sh1106, Ssd1306, Ssd1680,
        St7565, St7789, Xpt2046Calibrator,
    };
    #[cfg(feature = "page-transitions")]
    pub use liuli_render::{DualTransitionFrame, EdgeShadow, EdgeSide, LayerSlice};
    pub use liuli_text::storage::IoMetrics;
    pub use liuli_text::{
        BlockCache, FontCacheStats, FontFace, FontProvider, FontSet, FontSlot, GlyphPoolCache,
        HybridFontSet, Lf4Font, MetricsCache, ReadAt, ReadError, SparseIndex, StoredFont,
        StreamingFont,
    };

    pub use crate::{Engine, InitialFocusRing, Storage, TextOwner};
}
