//! Shared angular geometry for scales, concentric tracks and needles.
use liuli::{prelude::*, render::vector::sin_cos_q12};

/// Clockwise degrees measured from the positive x-axis. Negative sweeps run anticlockwise.
#[derive(Clone, Copy)]
pub struct RadialScale {
    pub min: i16,
    pub max: i16,
    pub start_deg: i16,
    pub sweep_deg: i16,
}
impl RadialScale {
    pub fn angle(self, value: i16) -> i32 {
        if self.max <= self.min {
            return i32::from(self.start_deg);
        }
        let offset = i64::from(value.clamp(self.min, self.max)) - i64::from(self.min);
        i32::from(self.start_deg)
            + (offset * i64::from(self.sweep_deg.clamp(-360, 360))
                / (i64::from(self.max) - i64::from(self.min))) as i32
    }
    pub fn arc(
        self,
        face: DialFace,
        from: i16,
        to: i16,
        width: u8,
        color: Rgb565,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let start = self.angle(from);
        let sweep = self.angle(to) - start;
        if sweep == 0 || face.radius == 0 || width == 0 {
            return Ok(());
        }
        let low = if sweep < 0 { start + sweep } else { start };
        canvas.arc(
            face.center,
            face.radius,
            low.rem_euclid(360) as i16,
            sweep.unsigned_abs() as i16,
            width,
            false,
            color,
        )
    }
    /// Label a value at its angular position with the actual font metrics.
    pub fn label(
        self,
        face: DialFace,
        value: i16,
        text: &str,
        font: FontId,
        color: Rgb565,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let point = face.point(self.angle(value));
        let size = canvas.measure_text(font, text, canvas.size().width);
        let height = canvas.line_height(font);
        canvas.text(
            Rect::new(
                point.x.saturating_sub((size.width / 2) as i32),
                point.y.saturating_sub((height / 2) as i32),
                size.width,
                height,
            ),
            text,
            color,
            font,
            TextAlign::Center,
        )
    }

    pub fn ticks(
        self,
        face: DialFace,
        count: u8,
        major_every: u8,
        color: Rgb565,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if count < 2 || face.radius < 2 {
            return Ok(());
        }
        let sweep = i32::from(self.sweep_deg.clamp(-360, 360));
        for i in 0..count {
            let angle = i32::from(self.start_deg) + sweep * i32::from(i) / i32::from(count - 1);
            let major = i % major_every.max(1) == 0;
            let length = (face.radius / if major { 5 } else { 10 }).max(1);
            canvas.line(
                face.inset(length).point(angle),
                face.point(angle),
                color,
                if major { 2 } else { 1 },
                false,
            )?;
        }
        Ok(())
    }
}

/// Local dial geometry shared by ticks, tracks and an optional bitmap pointer.
#[derive(Clone, Copy)]
pub struct DialFace {
    pub center: Point,
    pub radius: u16,
}
impl DialFace {
    pub fn fit(size: Size, margin: u16) -> Self {
        let radius =
            (size.width.min(size.height).saturating_sub(1) / 2).min(u32::from(u16::MAX)) as u16;
        Self {
            center: Point::new((size.width / 2) as i32, (size.height / 2) as i32),
            radius: radius.saturating_sub(margin),
        }
    }
    pub fn inset(self, amount: u16) -> Self {
        Self {
            radius: self.radius.saturating_sub(amount),
            ..self
        }
    }
    pub fn point(self, degrees: i32) -> Point {
        let (s, c) = sin_cos_q12(degrees);
        Point::new(
            self.center
                .x
                .saturating_add((i32::from(self.radius) * c) >> 12),
            self.center
                .y
                .saturating_add((i32::from(self.radius) * s) >> 12),
        )
    }
    /// Draw an image facing +X at zero degrees. Its rotation surface is centred on the dial.
    pub fn needle(
        self,
        image: &'static liuli::core::bitmap::Bitmap,
        degrees: i32,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let r = i32::from(self.radius);
        let side = 2 * u32::from(self.radius) + 1;
        let angle = ((degrees.rem_euclid(360) * 256 + 180) / 360) as u8;
        canvas.bitmap(
            Rect::new(
                self.center.x.saturating_sub(r),
                self.center.y.saturating_sub(r),
                side,
                side,
            ),
            image,
            angle,
            15,
        )
    }
}
