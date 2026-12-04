use crate::{
    geometry::Point,
    input::{GesturePhase, PointerId, RawInput, TransformGesture},
    node::NodeId,
};

#[derive(Copy, Clone, Eq, PartialEq)]
struct Contact {
    id: PointerId,
    origin: Point,
    pos: Point,
}

#[derive(Clone, Default, Eq, PartialEq)]
pub struct TouchPair {
    owner: Option<NodeId>,
    first: Option<Contact>,
    second: Option<Contact>,
    draining: [Option<PointerId>; 8],
    slop_px: u16,
    started: bool,
}

pub enum Delivery {
    Pass,
    Consume,
    Gesture(NodeId, TransformGesture),
}

#[inline]
fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x.is_infinite() {
        return x;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    for _ in 0..4 {
        y = 0.5 * (y + x / y);
    }
    y
}

#[inline]
fn atan_poly(t: f32) -> f32 {
    let t2 = t * t;
    t * (1.0
        - t2 * ((1.0 / 3.0)
            - t2 * ((1.0 / 5.0) - t2 * ((1.0 / 7.0) - t2 * ((1.0 / 9.0) - t2 * (1.0 / 11.0))))))
}

#[inline]
fn atan2_f32(y: f32, x: f32) -> f32 {
    use core::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

    if x == 0.0 && y == 0.0 {
        return 0.0;
    }
    let ax = x.abs();
    let ay = y.abs();
    if ax == 0.0 {
        return if y > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
    }
    let z = if ax >= ay { ay / ax } else { ax / ay };
    // tan(pi/8) = sqrt(2) - 1
    const TAN_PI_8: f32 = 0.41421356;
    let atan_z = if z > TAN_PI_8 {
        FRAC_PI_4 + atan_poly((z - 1.0) / (z + 1.0))
    } else {
        atan_poly(z)
    };
    let mut angle = if ax >= ay { atan_z } else { FRAC_PI_2 - atan_z };
    if x < 0.0 {
        angle = PI - angle;
    }
    if y < 0.0 {
        angle = -angle;
    }
    angle
}

impl TouchPair {
    pub const fn with_slop(mut self, slop_px: u16) -> Self {
        self.slop_px = slop_px;
        self
    }

    pub fn set_slop(&mut self, slop_px: u16) {
        self.slop_px = slop_px;
    }

    pub fn reset(&mut self) {
        let slop = self.slop_px;
        *self = Self::default();
        self.slop_px = slop;
    }

    pub fn owner(&self) -> Option<NodeId> {
        self.owner
    }

    pub fn has_second_contact(&self) -> bool {
        self.second.is_some()
    }

    /// Cancel the winning recognizer and consume releases from its old contacts.
    pub fn cancel(&mut self) -> Delivery {
        let last = if self.started {
            self.event(GesturePhase::Cancel)
        } else {
            Delivery::Pass
        };
        if let Some(id) = self.first.take().map(|p| p.id) {
            self.record_draining(id);
        }
        if let Some(id) = self.second.take().map(|p| p.id) {
            self.record_draining(id);
        }
        self.owner = None;
        self.started = false;
        last
    }

    fn record_draining(&mut self, id: PointerId) {
        if self.draining.contains(&Some(id)) {
            return;
        }
        if let Some(slot) = self.draining.iter_mut().find(|s| s.is_none()) {
            *slot = Some(id);
        } else {
            self.draining[0] = Some(id);
        }
    }

    pub fn feed(&mut self, input: RawInput, hit: Option<NodeId>) -> Delivery {
        if self.draining.iter().any(Option::is_some) {
            match input {
                RawInput::PointerCancel { id } | RawInput::PointerUp { id, .. } => {
                    if let Some(slot) = self.draining.iter_mut().find(|p| **p == Some(id)) {
                        *slot = None;
                        return Delivery::Consume;
                    }
                }
                RawInput::PointerMove { id, .. } if self.draining.contains(&Some(id)) => {
                    return Delivery::Consume;
                }
                RawInput::PointerDown { id, .. } => {
                    self.record_draining(id);
                    return Delivery::Consume;
                }
                _ => {}
            }
        }
        match input {
            RawInput::PointerDown { id, pos } => {
                let Some(owner) = hit else {
                    return if self.second.is_some() {
                        Delivery::Consume
                    } else {
                        Delivery::Pass
                    };
                };
                let next = Contact {
                    id,
                    origin: pos,
                    pos,
                };
                if self.first.is_none() {
                    self.owner = Some(owner);
                    self.first = Some(next);
                    self.started = false;
                    return Delivery::Pass;
                }
                if self.owner == Some(owner)
                    && self.second.is_none()
                    && self.first.is_some_and(|c| c.id != id)
                {
                    let first = self.first.as_mut().unwrap();
                    first.origin = first.pos;
                    self.second = Some(next);
                    if self.slop_px == 0 {
                        self.started = true;
                        return self.event(GesturePhase::Begin);
                    }
                    return Delivery::Consume;
                }
                if self.second.is_some() {
                    self.record_draining(id);
                    return Delivery::Consume;
                }
            }
            RawInput::PointerMove { id, pos } => {
                let is_first = self.first.is_some_and(|c| c.id == id);
                let is_second = !is_first && self.second.is_some_and(|c| c.id == id);
                if let Some(c) = if is_first {
                    self.first.as_mut()
                } else if is_second {
                    self.second.as_mut()
                } else {
                    None
                } {
                    c.pos = pos;
                    if !self.started {
                        if let (Some(a), Some(b)) = (self.first.as_mut(), self.second.as_mut()) {
                            let slop = u32::from(self.slop_px);
                            let moved = |p: &Contact| {
                                p.pos
                                    .x
                                    .abs_diff(p.origin.x)
                                    .max(p.pos.y.abs_diff(p.origin.y))
                                    >= slop
                            };
                            if moved(a) || moved(b) {
                                a.origin = a.pos;
                                b.origin = b.pos;
                                self.started = true;
                                return self.event(GesturePhase::Begin);
                            }
                            return Delivery::Consume;
                        }
                        return Delivery::Pass;
                    }
                    return self.event(GesturePhase::Update);
                }
            }
            RawInput::PointerUp { id, .. } | RawInput::PointerCancel { id } => {
                if self.first.is_some_and(|c| c.id == id) || self.second.is_some_and(|c| c.id == id)
                {
                    let single_release = !self.started && self.second.is_none();
                    let delivery = if self.started {
                        self.event(if matches!(input, RawInput::PointerCancel { .. }) {
                            GesturePhase::Cancel
                        } else {
                            GesturePhase::End
                        })
                    } else if single_release {
                        Delivery::Pass
                    } else {
                        Delivery::Consume
                    };
                    let remaining = if self.second.is_some() {
                        [self.first, self.second]
                            .into_iter()
                            .flatten()
                            .find(|c| c.id != id)
                            .map(|c| c.id)
                    } else {
                        None
                    };
                    let mut draining = self.draining;
                    self.reset();
                    self.draining = draining;
                    if let Some(rem_id) = remaining {
                        self.record_draining(rem_id);
                    }
                    let _ = &mut draining;
                    return delivery;
                }
            }
            _ => return Delivery::Pass,
        }
        if self.second.is_some() {
            Delivery::Consume
        } else {
            Delivery::Pass
        }
    }

    fn event(&self, phase: GesturePhase) -> Delivery {
        const MIN_BASELINE_PX: f32 = 4.0;
        let (Some(a), Some(b), Some(owner)) = (self.first, self.second, self.owner) else {
            return Delivery::Pass;
        };
        let middle = |a: Point, b: Point| {
            Point::new(
                ((i64::from(a.x) + i64::from(b.x)) / 2) as i32,
                ((i64::from(a.y) + i64::from(b.y)) / 2) as i32,
            )
        };
        let center = middle(a.pos, b.pos);
        let origin = middle(a.origin, b.origin);
        let delta = |a: i32, b: i32| (i64::from(b) - i64::from(a)) as f32;
        let (x0, y0) = (delta(a.origin.x, b.origin.x), delta(a.origin.y, b.origin.y));
        let (x, y) = (delta(a.pos.x, b.pos.x), delta(a.pos.y, b.pos.y));
        let base = sqrt_f32(x0 * x0 + y0 * y0);
        let dist = sqrt_f32(x * x + y * y);
        let eff_base = base.max(MIN_BASELINE_PX);
        let eff_dist = if base < MIN_BASELINE_PX {
            (dist + (MIN_BASELINE_PX - base)).max(0.0)
        } else {
            dist
        };
        Delivery::Gesture(
            owner,
            TransformGesture {
                phase,
                center,
                translation: Point::new(
                    center.x.saturating_sub(origin.x),
                    center.y.saturating_sub(origin.y),
                ),
                scale: eff_dist / eff_base,
                radians: atan2_f32(x0 * y - y0 * x, x0 * x + y0 * y),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

    #[test]
    fn no_std_math_matches_reference_values() {
        assert!((sqrt_f32(400.0) - 20.0).abs() < 1e-6);
        assert!((sqrt_f32(2.0) - core::f32::consts::SQRT_2).abs() < 1e-6);
        assert_eq!(sqrt_f32(0.0), 0.0);
        assert!((atan2_f32(0.0, 1.0) - 0.0).abs() < 1e-6);
        assert!((atan2_f32(1.0, 1.0) - FRAC_PI_4).abs() < 1e-6);
        assert!((atan2_f32(1.0, 0.0) - FRAC_PI_2).abs() < 1e-6);
        assert!((atan2_f32(-1.0, 0.0) + FRAC_PI_2).abs() < 1e-6);
        assert!((atan2_f32(0.0, -1.0) - PI).abs() < 1e-6);
        assert!((atan2_f32(3.0, -4.0) - 2.498_091_5).abs() < 1e-5);
        assert!((atan2_f32(-3.0, -4.0) + 2.498_091_5).abs() < 1e-5);
    }
}
