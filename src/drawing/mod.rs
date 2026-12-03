//! Phase-2 annotation toolkit (pure geometry + rasterize).
//!
//! No window / OS code here — easy to unit-test and study in isolation.

mod handle;
mod raster;
mod shape;
mod tools;

pub use handle::{hit_border, hit_handle, RectHandle, ResizeAnchor};
pub use raster::{
    bitmap_text_width, composite_shapes_bgra, draw_bitmap_text, draw_shape_xrgb, stroke_demo_h,
};
pub use shape::{
    clamp_stroke_width, Endpoint, Point, Shape, DEFAULT_STROKE_WIDTH, MAX_STROKE_WIDTH,
};
pub use tools::UiTool;
#[allow(unused_imports)]
pub use tools::Tool;

use crate::capture::MonitorRect;

/// Red only (Phase 2). Softbuffer `0x00RRGGBB` and BGRA channel forms.
pub const COLOR_RED_XRGB: u32 = 0x00E0_2020;
pub const COLOR_RED_BGRA: [u8; 4] = [0x20, 0x20, 0xE0, 0xFF];

#[derive(Debug, Clone)]
pub enum ShapeAdjust {
    None,
    Moving {
        index: usize,
        last: (i32, i32),
    },
    ResizingRect {
        index: usize,
        handle: RectHandle,
        anchor: ResizeAnchor,
    },
    DraggingEndpoint {
        index: usize,
        end: Endpoint,
    },
}

impl Default for ShapeAdjust {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone)]
pub struct DrawingState {
    pub ui_tool: UiTool,
    /// Pen width stamped onto newly started shapes.
    pub stroke_width: i32,
    pub shapes: Vec<Shape>,
    /// In-progress stroke.
    pub draft: Option<Shape>,
    /// Press point for the current draft (anchor corner / line start).
    pub draft_origin: Option<Point>,
    pub selected: Option<usize>,
    pub adjust: ShapeAdjust,
}

impl Default for DrawingState {
    fn default() -> Self {
        Self {
            ui_tool: UiTool::Pointer,
            stroke_width: DEFAULT_STROKE_WIDTH,
            shapes: Vec::new(),
            draft: None,
            draft_origin: None,
            selected: None,
            adjust: ShapeAdjust::None,
        }
    }
}

impl DrawingState {
    pub fn set_ui_tool(&mut self, tool: UiTool) {
        self.ui_tool = tool;
        self.draft = None;
        self.draft_origin = None;
        self.adjust = ShapeAdjust::None;
        if tool.is_draw_tool() {
            self.selected = None;
        }
    }

    pub fn set_stroke_width(&mut self, width: i32) {
        self.stroke_width = clamp_stroke_width(width);
    }

    pub fn begin_draw(&mut self, at: Point, ctrl: bool) {
        let Some(tool) = self.ui_tool.to_shape_tool() else {
            return;
        };
        self.selected = None;
        self.adjust = ShapeAdjust::None;
        self.draft_origin = Some(at);
        self.draft = Some(Shape::start(tool, at, self.stroke_width));
        if let Some(draft) = self.draft.as_mut() {
            draft.update_from(at, at, ctrl);
        }
    }

    pub fn drag(&mut self, at: Point, ctrl: bool) {
        match &self.adjust {
            ShapeAdjust::Moving { index, last } => {
                let idx = *index;
                let dx = at.x - last.0;
                let dy = at.y - last.1;
                if let Some(shape) = self.shapes.get_mut(idx) {
                    shape.translate_in_place(dx, dy);
                }
                self.adjust = ShapeAdjust::Moving {
                    index: idx,
                    last: (at.x, at.y),
                };
            }
            ShapeAdjust::ResizingRect {
                index,
                handle,
                anchor,
            } => {
                let idx = *index;
                let handle = *handle;
                let anchor = *anchor;
                let rect = anchor.apply(handle, (at.x, at.y));
                if let Some(shape) = self.shapes.get_mut(idx) {
                    shape.set_rect_bounds(rect);
                }
            }
            ShapeAdjust::DraggingEndpoint { index, end } => {
                let idx = *index;
                let end = *end;
                if let Some(shape) = self.shapes.get_mut(idx) {
                    shape.set_endpoint(end, at, ctrl);
                }
            }
            ShapeAdjust::None => {
                if let (Some(draft), Some(origin)) = (self.draft.as_mut(), self.draft_origin) {
                    draft.update_from(origin, at, ctrl);
                }
            }
        }
    }

    pub fn end_drag(&mut self) {
        match self.adjust {
            ShapeAdjust::None => {
                if let Some(draft) = self.draft.take() {
                    if draft.is_meaningful() {
                        self.shapes.push(draft);
                    }
                    // Stay unselected after draw — handles only appear in Pointer mode.
                    self.selected = None;
                }
                self.draft_origin = None;
            }
            ShapeAdjust::Moving { index, .. }
            | ShapeAdjust::ResizingRect { index, .. }
            | ShapeAdjust::DraggingEndpoint { index, .. } => {
                if let Some(shape) = self.shapes.get(index) {
                    if shape.is_too_small() {
                        self.shapes.remove(index);
                        self.selected = None;
                    } else {
                        self.selected = Some(index);
                    }
                }
                self.adjust = ShapeAdjust::None;
            }
        }
    }

    pub fn begin_move_selected(&mut self, at: (i32, i32)) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        if self.shapes.get(index).is_none() {
            return false;
        }
        self.adjust = ShapeAdjust::Moving { index, last: at };
        true
    }

    pub fn begin_resize_selected(&mut self, handle: RectHandle, _at: (i32, i32)) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        let Some(bounds) = self.shapes.get(index).and_then(|s| s.rect_bounds()) else {
            return false;
        };
        self.adjust = ShapeAdjust::ResizingRect {
            index,
            handle,
            anchor: ResizeAnchor::for_handle(handle, bounds),
        };
        true
    }

    pub fn begin_endpoint_drag(&mut self, end: Endpoint) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        if !matches!(
            self.shapes.get(index),
            Some(Shape::Line { .. } | Shape::Arrow { .. })
        ) {
            return false;
        }
        self.adjust = ShapeAdjust::DraggingEndpoint { index, end };
        true
    }

    /// Topmost interactive shape under the point (stroke only).
    pub fn hit_shape_index(&self, at: (i32, i32)) -> Option<usize> {
        self.shapes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, s)| s.hits_stroke(at))
            .map(|(i, _)| i)
    }

    pub fn select_at(&mut self, at: (i32, i32)) -> bool {
        if let Some(i) = self.hit_shape_index(at) {
            self.selected = Some(i);
            true
        } else {
            self.selected = None;
            false
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.adjust = ShapeAdjust::None;
        self.draft = None;
        self.draft_origin = None;
    }

    pub fn delete_selected(&mut self) -> bool {
        let Some(index) = self.selected.take() else {
            return false;
        };
        self.adjust = ShapeAdjust::None;
        self.draft = None;
        self.draft_origin = None;
        if index < self.shapes.len() {
            self.shapes.remove(index);
            true
        } else {
            false
        }
    }

    pub fn undo(&mut self) {
        let _ = self.draft.take();
        self.draft_origin = None;
        self.adjust = ShapeAdjust::None;
        if let Some(sel) = self.selected {
            if sel + 1 == self.shapes.len() {
                self.selected = None;
            } else if sel >= self.shapes.len().saturating_sub(1) {
                self.selected = self.shapes.len().checked_sub(2);
            }
        }
        self.shapes.pop();
        if self.shapes.is_empty() {
            self.selected = None;
        } else if let Some(sel) = self.selected {
            if sel >= self.shapes.len() {
                self.selected = Some(self.shapes.len() - 1);
            }
        }
    }

    pub fn shapes_for_selection_crop(&self, sel: MonitorRect) -> Vec<Shape> {
        let mut out: Vec<Shape> = self
            .shapes
            .iter()
            .map(|s| s.offset(-sel.x, -sel.y))
            .collect();
        if let Some(d) = self.draft.as_ref() {
            out.push(d.offset(-sel.x, -sel.y));
        }
        out
    }
}
