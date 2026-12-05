//! Phase-2 annotation toolkit (pure geometry + rasterize).
//!
//! No window / OS code here — easy to unit-test and study in isolation.

mod color;
mod handle;
mod raster;
mod shape;
mod tools;

pub use color::{
    format_fields, parse_fields, ColorFormat, COLOR_PRESETS, DEFAULT_STROKE_COLOR,
};
pub use handle::{hit_border, RectHandle, ResizeAnchor};
pub use raster::{
    bitmap_text_width, composite_shapes_bgra, draw_bitmap_text, draw_shape_xrgb, stroke_demo_h,
};
pub use shape::{
    clamp_stroke_width, snap_rotation, Endpoint, Point, Shape, DEFAULT_STROKE_WIDTH,
    MAX_STROKE_WIDTH,
};
pub use tools::UiTool;
#[allow(unused_imports)]
pub use tools::Tool;

use crate::capture::MonitorRect;

/// Softbuffer `0x00RRGGBB` and BGRA channel forms (legacy red default).
#[allow(dead_code)]
pub const COLOR_RED_XRGB: u32 = DEFAULT_STROKE_COLOR;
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
        /// Frozen pivot for world↔local while resizing a rotated shape.
        pivot: (f64, f64),
        rotation: f64,
        /// World position of the fixed opposite point (keeps resize stable when rotated).
        fixed_world: (f64, f64),
        /// Freehand points at gesture start — scale from these every frame (no drift).
        start_freehand: Option<Vec<Point>>,
    },
    Rotating {
        index: usize,
        center: (f64, f64),
        start_pointer_angle: f64,
        start_rotation: f64,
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
    /// Pen colour (xRGB) stamped onto newly started shapes.
    pub stroke_color: u32,
    /// When true, new rect/ellipse shapes are filled with `stroke_color`.
    pub fill_enabled: bool,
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
            stroke_color: DEFAULT_STROKE_COLOR,
            fill_enabled: false,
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

    pub fn set_stroke_color(&mut self, color: u32) {
        self.stroke_color = color & 0x00FF_FFFF;
    }

    pub fn toggle_fill(&mut self) {
        self.fill_enabled = !self.fill_enabled;
    }

    pub fn begin_draw(&mut self, at: Point, ctrl: bool) {
        let Some(tool) = self.ui_tool.to_shape_tool() else {
            return;
        };
        self.selected = None;
        self.adjust = ShapeAdjust::None;
        self.draft_origin = Some(at);
        self.draft = Some(Shape::start(
            tool,
            at,
            self.stroke_width,
            self.stroke_color,
            self.fill_enabled,
        ));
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
                pivot,
                rotation,
                fixed_world,
                start_freehand,
            } => {
                let idx = *index;
                let handle = *handle;
                let anchor = *anchor;
                let pivot = *pivot;
                let rotation = *rotation;
                let fixed_world = *fixed_world;
                let local = if rotation.abs() > 1e-6 {
                    let (lx, ly) =
                        Shape::world_to_local_about(at.x as f64, at.y as f64, pivot.0, pivot.1, rotation);
                    (lx.round() as i32, ly.round() as i32)
                } else {
                    (at.x, at.y)
                };
                let rect = anchor.apply(handle, local);
                if let Some(shape) = self.shapes.get_mut(idx) {
                    if let Some(src) = start_freehand.as_ref() {
                        shape.set_freehand_from_scaled(src, rect);
                    } else {
                        shape.set_rect_bounds(rect);
                    }
                    if rotation.abs() > 1e-6 {
                        if let Some(bounds) = shape.rect_bounds() {
                            let (flx, fly) = fixed_local_for_handle(handle, bounds);
                            let (cx, cy) = (
                                bounds.x as f64 + bounds.width as f64 / 2.0,
                                bounds.y as f64 + bounds.height as f64 / 2.0,
                            );
                            let (wx, wy) =
                                local_to_world_about(flx as f64, fly as f64, cx, cy, rotation);
                            let dx = (fixed_world.0 - wx).round() as i32;
                            let dy = (fixed_world.1 - wy).round() as i32;
                            if dx != 0 || dy != 0 {
                                shape.translate_in_place(dx, dy);
                            }
                        }
                    }
                }
            }
            ShapeAdjust::Rotating {
                index,
                center,
                start_pointer_angle,
                start_rotation,
            } => {
                let idx = *index;
                let center = *center;
                let start_pointer_angle = *start_pointer_angle;
                let start_rotation = *start_rotation;
                let angle = (at.y as f64 - center.1).atan2(at.x as f64 - center.0);
                let mut rotation = start_rotation + (angle - start_pointer_angle);
                if ctrl {
                    rotation = snap_rotation(rotation);
                }
                if let Some(shape) = self.shapes.get_mut(idx) {
                    shape.set_rotation(rotation);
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
                        // Keep focus so resize / rotate can follow immediately.
                        self.selected = Some(self.shapes.len() - 1);
                    } else {
                        self.selected = None;
                    }
                }
                self.draft_origin = None;
            }
            ShapeAdjust::Moving { index, .. }
            | ShapeAdjust::ResizingRect { index, .. }
            | ShapeAdjust::Rotating { index, .. }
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
        let Some(shape) = self.shapes.get(index) else {
            return false;
        };
        let Some(bounds) = shape.rect_bounds() else {
            return false;
        };
        let pivot = shape.center_f().unwrap_or((0.0, 0.0));
        let rotation = shape.rotation();
        let (flx, fly) = fixed_local_for_handle(handle, bounds);
        let fixed_world = if rotation.abs() > 1e-6 {
            local_to_world_about(flx as f64, fly as f64, pivot.0, pivot.1, rotation)
        } else {
            (flx as f64, fly as f64)
        };
        let start_freehand = match shape {
            Shape::Freehand { points, .. } => Some(points.clone()),
            _ => None,
        };
        self.adjust = ShapeAdjust::ResizingRect {
            index,
            handle,
            anchor: ResizeAnchor::for_handle(handle, bounds),
            pivot,
            rotation,
            fixed_world,
            start_freehand,
        };
        true
    }

    pub fn begin_rotate_selected(&mut self, at: (i32, i32)) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        let Some(shape) = self.shapes.get(index) else {
            return false;
        };
        if !shape.supports_rotation() {
            return false;
        }
        let Some(center) = shape.center_f() else {
            return false;
        };
        let start_pointer_angle = (at.1 as f64 - center.1).atan2(at.0 as f64 - center.0);
        self.adjust = ShapeAdjust::Rotating {
            index,
            center,
            start_pointer_angle,
            start_rotation: shape.rotation(),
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

fn fixed_local_for_handle(handle: RectHandle, bounds: MonitorRect) -> (i32, i32) {
    let left = bounds.x;
    let top = bounds.y;
    let right = bounds.x + bounds.width as i32;
    let bottom = bounds.y + bounds.height as i32;
    let mx = left + (bounds.width as i32) / 2;
    let my = top + (bounds.height as i32) / 2;
    match handle {
        RectHandle::Nw => (right, bottom),
        RectHandle::N => (mx, bottom),
        RectHandle::Ne => (left, bottom),
        RectHandle::E => (left, my),
        RectHandle::Se => (left, top),
        RectHandle::S => (mx, top),
        RectHandle::Sw => (right, top),
        RectHandle::W => (right, my),
    }
}

fn local_to_world_about(x: f64, y: f64, cx: f64, cy: f64, rotation: f64) -> (f64, f64) {
    if rotation.abs() <= 1e-6 {
        return (x, y);
    }
    let (s, c) = rotation.sin_cos();
    let dx = x - cx;
    let dy = y - cy;
    (cx + dx * c - dy * s, cy + dx * s + dy * c)
}
