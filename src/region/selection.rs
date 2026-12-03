//! Pure selection rectangle state (no windows).

use crate::capture::{DragRect, MonitorRect};

/// Hit-test / resize grip on the selection border.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
}

impl Handle {
    pub const ALL: [Handle; 8] = [
        Handle::Nw,
        Handle::N,
        Handle::Ne,
        Handle::E,
        Handle::Se,
        Handle::S,
        Handle::Sw,
        Handle::W,
    ];

    /// Center of this handle for a normalized rect (desktop coords).
    pub fn center(self, rect: MonitorRect) -> (i32, i32) {
        let left = rect.x;
        let top = rect.y;
        let right = rect.x + rect.width as i32 - 1;
        let bottom = rect.y + rect.height as i32 - 1;
        let mx = left + (rect.width as i32) / 2;
        let my = top + (rect.height as i32) / 2;
        match self {
            Handle::Nw => (left, top),
            Handle::N => (mx, top),
            Handle::Ne => (right, top),
            Handle::E => (right, my),
            Handle::Se => (right, bottom),
            Handle::S => (mx, bottom),
            Handle::Sw => (left, bottom),
            Handle::W => (left, my),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionPhase {
    #[default]
    Idle,
    Dragging,
    Selected,
    AdjustingResize,
    AdjustingMove,
}

const HANDLE_HIT: i32 = 8;
const BORDER_HIT: i32 = 8;
pub const HANDLE_DRAW_SIZE: i32 = 7;

/// Fixed opposite edge/corner for the current resize gesture.
#[derive(Debug, Clone, Copy, Default)]
struct ResizeAnchor {
    /// Fixed left (for E / Ne / Se) or right (for W / Nw / Sw); unused axis ignored.
    x: i32,
    /// Fixed top (for S / Se / Sw) or bottom (for N / Ne / Nw); unused axis ignored.
    y: i32,
    /// Unchanging horizontal span ends for pure N/S edge drags.
    left: i32,
    right: i32,
    /// Unchanging vertical span ends for pure E/W edge drags.
    top: i32,
    bottom: i32,
}

#[derive(Debug, Clone, Default)]
pub struct SelectionState {
    pub phase: SelectionPhase,
    drag: DragRect,
    resize_handle: Option<Handle>,
    resize_anchor: ResizeAnchor,
    /// Desktop point under cursor when move began, relative to rect top-left.
    move_grab: (i32, i32),
    /// Width/height captured at move start so size stays stable.
    move_size: (u32, u32),
}

impl SelectionState {
    pub fn begin(&mut self, at: (i32, i32)) {
        self.drag = DragRect::from_points(at, at);
        self.phase = SelectionPhase::Dragging;
        self.resize_handle = None;
    }

    pub fn drag_to(&mut self, at: (i32, i32)) {
        self.drag.x1 = at.0;
        self.drag.y1 = at.1;
    }

    pub fn end_drag(&mut self) {
        self.normalize_corners();
        self.phase = SelectionPhase::Selected;
        self.resize_handle = None;
    }

    pub fn begin_resize(&mut self, handle: Handle, _at: (i32, i32)) {
        self.normalize_corners();
        let rect = self.drag.normalized();
        let left = rect.x;
        let top = rect.y;
        let right = rect.x + rect.width as i32;
        let bottom = rect.y + rect.height as i32;
        // Lock the opposite edge/corner for the whole gesture so crossing a side
        // only swaps which edge is "free" — the anchor never moves.
        self.resize_anchor = match handle {
            Handle::Nw => ResizeAnchor {
                x: right,
                y: bottom,
                left,
                right,
                top,
                bottom,
            },
            Handle::N => ResizeAnchor {
                x: 0,
                y: bottom,
                left,
                right,
                top,
                bottom,
            },
            Handle::Ne => ResizeAnchor {
                x: left,
                y: bottom,
                left,
                right,
                top,
                bottom,
            },
            Handle::E => ResizeAnchor {
                x: left,
                y: 0,
                left,
                right,
                top,
                bottom,
            },
            Handle::Se => ResizeAnchor {
                x: left,
                y: top,
                left,
                right,
                top,
                bottom,
            },
            Handle::S => ResizeAnchor {
                x: 0,
                y: top,
                left,
                right,
                top,
                bottom,
            },
            Handle::Sw => ResizeAnchor {
                x: right,
                y: top,
                left,
                right,
                top,
                bottom,
            },
            Handle::W => ResizeAnchor {
                x: right,
                y: 0,
                left,
                right,
                top,
                bottom,
            },
        };
        self.resize_handle = Some(handle);
        self.phase = SelectionPhase::AdjustingResize;
    }

    pub fn resize_to(&mut self, at: (i32, i32)) {
        let Some(handle) = self.resize_handle else {
            return;
        };
        let a = self.resize_anchor;
        // Free point follows the cursor; anchor stays put (allows side-swap).
        let (x0, y0, x1, y1) = match handle {
            Handle::Nw => (at.0, at.1, a.x, a.y),
            Handle::N => (a.left, at.1, a.right, a.y),
            Handle::Ne => (a.x, at.1, at.0, a.y),
            Handle::E => (a.x, a.top, at.0, a.bottom),
            Handle::Se => (a.x, a.y, at.0, at.1),
            Handle::S => (a.left, a.y, a.right, at.1),
            Handle::Sw => (at.0, a.y, a.x, at.1),
            Handle::W => (at.0, a.top, a.x, a.bottom),
        };
        self.drag = DragRect { x0, y0, x1, y1 };
    }

    pub fn begin_move(&mut self, at: (i32, i32)) {
        self.normalize_corners();
        let rect = self.drag.normalized();
        self.move_grab = (at.0 - rect.x, at.1 - rect.y);
        self.move_size = (rect.width, rect.height);
        self.phase = SelectionPhase::AdjustingMove;
    }

    pub fn move_to(&mut self, at: (i32, i32)) {
        let w = self.move_size.0 as i32;
        let h = self.move_size.1 as i32;
        let left = at.0 - self.move_grab.0;
        let top = at.1 - self.move_grab.1;
        // DragRect::normalized width = max-min, so x1 = left + width.
        self.drag.x0 = left;
        self.drag.y0 = top;
        self.drag.x1 = left + w;
        self.drag.y1 = top + h;
    }

    pub fn end_adjust(&mut self) {
        self.normalize_corners();
        self.phase = SelectionPhase::Selected;
        self.resize_handle = None;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn normalized(&self) -> Option<MonitorRect> {
        match self.phase {
            SelectionPhase::Idle => None,
            SelectionPhase::Dragging
            | SelectionPhase::Selected
            | SelectionPhase::AdjustingResize
            | SelectionPhase::AdjustingMove => {
                let r = self.drag.normalized();
                if r.width == 0 || r.height == 0 {
                    None
                } else {
                    Some(r)
                }
            }
        }
    }

    /// What the pointer is over for a Selected (or hover) hit-test.
    pub fn hit_test(&self, at: (i32, i32)) -> SelectionHit {
        let Some(rect) = self.normalized() else {
            return SelectionHit::Outside;
        };
        if let Some(handle) = hit_handle(rect, at) {
            return SelectionHit::Handle(handle);
        }
        if hit_border(rect, at) {
            return SelectionHit::Border;
        }
        if rect.contains_point(at.0, at.1) {
            return SelectionHit::Interior;
        }
        SelectionHit::Outside
    }

    fn normalize_corners(&mut self) {
        let r = self.drag.normalized();
        self.drag.x0 = r.x;
        self.drag.y0 = r.y;
        self.drag.x1 = r.x + r.width as i32;
        self.drag.y1 = r.y + r.height as i32;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionHit {
    Outside,
    Interior,
    Border,
    Handle(Handle),
}

fn hit_handle(rect: MonitorRect, at: (i32, i32)) -> Option<Handle> {
    for handle in Handle::ALL {
        let (hx, hy) = handle.center(rect);
        if (at.0 - hx).abs() <= HANDLE_HIT && (at.1 - hy).abs() <= HANDLE_HIT {
            return Some(handle);
        }
    }
    None
}

fn hit_border(rect: MonitorRect, at: (i32, i32)) -> bool {
    if !expanded_contains(rect, at, BORDER_HIT) {
        return false;
    }
    // Deep interior (inset by border band) is for drawing, not move.
    let inset_w = rect.width.saturating_sub((BORDER_HIT * 2) as u32);
    let inset_h = rect.height.saturating_sub((BORDER_HIT * 2) as u32);
    if inset_w > 0
        && inset_h > 0
        && at.0 >= rect.x + BORDER_HIT
        && at.1 >= rect.y + BORDER_HIT
        && at.0 < rect.x + rect.width as i32 - BORDER_HIT
        && at.1 < rect.y + rect.height as i32 - BORDER_HIT
    {
        return false;
    }
    true
}

fn expanded_contains(rect: MonitorRect, at: (i32, i32), pad: i32) -> bool {
    at.0 >= rect.x - pad
        && at.1 >= rect.y - pad
        && at.0 < rect.x + rect.width as i32 + pad
        && at.1 < rect.y + rect.height as i32 + pad
}
