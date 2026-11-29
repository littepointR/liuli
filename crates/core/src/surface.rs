//! Pixel planes expose maximal contiguous spans regardless of backing storage.
use crate::capacity::BuildError;
use alloc::vec::Vec;
use core::ops::{Index, IndexMut};

pub struct Plane<T: 'static>(Backing<T>);
enum Backing<T: 'static> {
    Linear(Vec<T>),
    #[cfg(feature = "layer-pool")]
    Blocks(crate::layer_memory::Lease<T>),
}

impl<T> From<Vec<T>> for Plane<T> {
    fn from(v: Vec<T>) -> Self {
        Self(Backing::Linear(v))
    }
}
impl<T> Default for Plane<T> {
    fn default() -> Self {
        Self::from(Vec::new())
    }
}
impl<T> FromIterator<T> for Plane<T> {
    fn from_iter<I: IntoIterator<Item = T>>(i: I) -> Self {
        Self::from(Vec::from_iter(i))
    }
}
impl<T: Default + Copy> Plane<T> {
    pub(crate) fn linear(len: usize) -> Result<Self, BuildError> {
        let mut v = Vec::new();
        v.try_reserve_exact(len)
            .map_err(|_| BuildError::LayerPixels)?;
        v.resize(len, T::default());
        Ok(v.into())
    }
}
impl<T> Plane<T> {
    #[cfg(feature = "layer-pool")]
    pub(crate) fn leased(v: crate::layer_memory::Lease<T>) -> Self {
        Self(Backing::Blocks(v))
    }
    pub fn len(&self) -> usize {
        match &self.0 {
            Backing::Linear(v) => v.len(),
            #[cfg(feature = "layer-pool")]
            Backing::Blocks(v) => v.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// A span ends at the physical block boundary or the logical end, whichever comes first.
    #[inline]
    pub fn span(&self, i: usize) -> &[T] {
        match &self.0 {
            Backing::Linear(v) => &v[i..],
            #[cfg(feature = "layer-pool")]
            Backing::Blocks(v) => v.span(i),
        }
    }
    #[inline]
    pub fn span_mut(&mut self, i: usize) -> &mut [T] {
        match &mut self.0 {
            Backing::Linear(v) => &mut v[i..],
            #[cfg(feature = "layer-pool")]
            Backing::Blocks(v) => v.span_mut(i),
        }
    }
}
impl<T> Index<usize> for Plane<T> {
    type Output = T;
    #[inline]
    fn index(&self, i: usize) -> &T {
        &self.span(i)[0]
    }
}
impl<T> IndexMut<usize> for Plane<T> {
    #[inline]
    fn index_mut(&mut self, i: usize) -> &mut T {
        &mut self.span_mut(i)[0]
    }
}
impl<T: Copy> Plane<T> {
    pub fn copy_from_plane(
        &mut self,
        mut dst: usize,
        src: &Self,
        mut offset: usize,
        mut len: usize,
    ) {
        while len > 0 {
            let a = src.span(offset);
            let b = self.span_mut(dst);
            let n = len.min(a.len()).min(b.len());
            assert!(n > 0);
            b[..n].copy_from_slice(&a[..n]);
            dst += n;
            offset += n;
            len -= n;
        }
    }
    pub fn contiguous_mut(&mut self) -> Option<&mut [T]> {
        match &mut self.0 {
            Backing::Linear(v) => Some(v),
            #[cfg(feature = "layer-pool")]
            Backing::Blocks(_) => None,
        }
    }
}
impl Plane<u8> {
    #[inline]
    pub fn coverage(&self, i: usize) -> u8 {
        (self[i / 2] >> ((i & 1) * 4)) & 15
    }
    #[inline]
    pub fn set_coverage(&mut self, i: usize, value: u8) {
        let shift = (i & 1) * 4;
        let byte = &mut self[i / 2];
        *byte = (*byte & !(15 << shift)) | ((value & 15) << shift);
    }
}
/// Split a linear pixel range into rectangular pieces without crossing a span boundary.
/// Whole adjacent rows stay together when possible.
pub fn piece(
    rect: crate::geometry::Rect,
    consumed: usize,
    available: usize,
) -> crate::geometry::Rect {
    let w = rect.w as usize;
    let col = consumed % w;
    let row = consumed / w;
    let rows = if col == 0 {
        (available / w).min(rect.h as usize - row)
    } else {
        0
    };
    crate::geometry::Rect::new(
        rect.x.saturating_add_unsigned(col as u32),
        rect.y.saturating_add_unsigned(row as u32),
        if rows > 0 {
            rect.w
        } else {
            available.min(w - col) as u32
        },
        rows.max(1) as u32,
    )
}
