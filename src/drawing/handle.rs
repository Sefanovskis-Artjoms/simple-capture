//! Resize grips shared by interactive rectangles (desktop space).

use crate::capture::MonitorRect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RectHandle {
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
}

impl RectHandle {
    pub const ALL: [RectHandle; 8] = [
        RectHandle::Nw,
        RectHandle::N,
        RectHandle::Ne,
        RectHandle::E,
        RectHandle::Se,
        RectHandle::S,
        RectHandle::Sw,
        RectHandle::W,
    ];

    pub fn center(self, rect: MonitorRect) -> (i32, i32) {
        let left = rect.x;
        let top = rect.y;
        let right = rect.x + rect.width as i32 - 1;
        let bottom = rect.y + rect.height as i32 - 1;
        let mx = left + (rect.width as i32) / 2;
        let my = top + (rect.height as i32) / 2;
        match self {
            RectHandle::Nw => (left, top),
            RectHandle::N => (mx, top),
            RectHandle::Ne => (right, top),
            RectHandle::E => (right, my),
            RectHandle::Se => (right, bottom),
            RectHandle::S => (mx, bottom),
            RectHandle::Sw => (left, bottom),
            RectHandle::W => (left, my),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ResizeAnchor {
    pub x: i32,
    pub y: i32,
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

impl ResizeAnchor {
    pub fn for_handle(handle: RectHandle, rect: MonitorRect) -> Self {
        let left = rect.x;
        let top = rect.y;
        let right = rect.x + rect.width as i32;
        let bottom = rect.y + rect.height as i32;
        match handle {
            RectHandle::Nw => Self {
                x: right,
                y: bottom,
                left,
                right,
                top,
                bottom,
            },
            RectHandle::N => Self {
                x: 0,
                y: bottom,
                left,
                right,
                top,
                bottom,
            },
            RectHandle::Ne => Self {
                x: left,
                y: bottom,
                left,
                right,
                top,
                bottom,
            },
            RectHandle::E => Self {
                x: left,
                y: 0,
                left,
                right,
                top,
                bottom,
            },
            RectHandle::Se => Self {
                x: left,
                y: top,
                left,
                right,
                top,
                bottom,
            },
            RectHandle::S => Self {
                x: 0,
                y: top,
                left,
                right,
                top,
                bottom,
            },
            RectHandle::Sw => Self {
                x: right,
                y: top,
                left,
                right,
                top,
                bottom,
            },
            RectHandle::W => Self {
                x: right,
                y: 0,
                left,
                right,
                top,
                bottom,
            },
        }
    }

    pub fn apply(self, handle: RectHandle, at: (i32, i32)) -> MonitorRect {
        let (x0, y0, x1, y1) = match handle {
            RectHandle::Nw => (at.0, at.1, self.x, self.y),
            RectHandle::N => (self.left, at.1, self.right, self.y),
            RectHandle::Ne => (self.x, at.1, at.0, self.y),
            RectHandle::E => (self.x, self.top, at.0, self.bottom),
            RectHandle::Se => (self.x, self.y, at.0, at.1),
            RectHandle::S => (self.left, self.y, self.right, at.1),
            RectHandle::Sw => (at.0, self.y, self.x, at.1),
            RectHandle::W => (at.0, self.top, self.x, self.bottom),
        };
        let left = x0.min(x1);
        let top = y0.min(y1);
        let right = x0.max(x1);
        let bottom = y0.max(y1);
        MonitorRect {
            x: left,
            y: top,
            width: (right - left).max(0) as u32,
            height: (bottom - top).max(0) as u32,
        }
    }
}

pub const HANDLE_HIT: i32 = 8;
pub const BORDER_HIT: i32 = 8;
/// Distance from mid-top edge to the rotate grip (local −Y).
pub const ROTATE_HANDLE_OFFSET: i32 = 28;

pub fn hit_handle(rect: MonitorRect, at: (i32, i32)) -> Option<RectHandle> {
    for handle in RectHandle::ALL {
        let (hx, hy) = handle.center(rect);
        if (at.0 - hx).abs() <= HANDLE_HIT && (at.1 - hy).abs() <= HANDLE_HIT {
            return Some(handle);
        }
    }
    None
}

pub fn hit_border(rect: MonitorRect, at: (i32, i32)) -> bool {
    hit_border_pad(rect, at, BORDER_HIT)
}

pub fn hit_border_pad(rect: MonitorRect, at: (i32, i32), pad: i32) -> bool {
    let pad = pad.max(1);
    if at.0 < rect.x - pad
        || at.1 < rect.y - pad
        || at.0 >= rect.x + rect.width as i32 + pad
        || at.1 >= rect.y + rect.height as i32 + pad
    {
        return false;
    }
    let inset_w = rect.width.saturating_sub((pad * 2) as u32);
    let inset_h = rect.height.saturating_sub((pad * 2) as u32);
    if inset_w > 0
        && inset_h > 0
        && at.0 >= rect.x + pad
        && at.1 >= rect.y + pad
        && at.0 < rect.x + rect.width as i32 - pad
        && at.1 < rect.y + rect.height as i32 - pad
    {
        return false;
    }
    true
}
