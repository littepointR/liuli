use liuli::prelude::InstantMs;

/// Hold each end of the page, scrolling down and back before advancing tabs.
pub(super) struct Slideshow {
    start: InstantMs,
    pub offset: i32,
}
impl Slideshow {
    pub fn new(start: InstantMs) -> Self {
        Self { start, offset: 0 }
    }
    pub fn advance(&mut self, now: InstantMs, limit: i32) -> bool {
        let extent = limit.max(0) as u64;
        let travel = extent.saturating_mul(4).max(600);
        let elapsed = now.0.saturating_sub(self.start.0);
        let down = elapsed.saturating_sub(500).min(travel);
        let up = elapsed.saturating_sub(1000 + travel).min(travel);
        self.offset = (extent * (down - up) / travel) as i32;
        if elapsed >= 1500 + 2 * travel {
            self.start = now;
            self.offset = 0;
            true
        } else {
            false
        }
    }
}
