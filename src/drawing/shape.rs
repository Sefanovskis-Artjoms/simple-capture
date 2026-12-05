//! Drawable shapes (desktop-space coordinates in the region session).

use crate::capture::MonitorRect;

use super::tools::Tool;

pub const DEFAULT_STROKE_WIDTH: i32 = 3;
pub const MIN_STROKE_WIDTH: i32 = 1;
pub const MAX_STROKE_WIDTH: i32 = 64;

pub fn clamp_stroke_width(w: i32) -> i32 {
    w.clamp(MIN_STROKE_WIDTH, MAX_STROKE_WIDTH)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn offset(self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Shape {
    Rect {
        a: Point,
        b: Point,
        stroke_width: i32,
        stroke_color: u32,
        /// Fill interior with `stroke_color` when true.
        filled: bool,
        /// Rotation around the AABB centre (radians).
        rotation: f64,
    },
    Line {
        a: Point,
        b: Point,
        stroke_width: i32,
        stroke_color: u32,
    },
    Arrow {
        a: Point,
        b: Point,
        stroke_width: i32,
        stroke_color: u32,
    },
    /// Ellipse inscribed in the axis-aligned box from corner `a` to corner `b`
    /// (Paint-style). Ctrl while drawing squares the box → circle.
    Circle {
        a: Point,
        b: Point,
        stroke_width: i32,
        stroke_color: u32,
        filled: bool,
        /// Rotation around the AABB centre (radians).
        rotation: f64,
    },
    Freehand {
        points: Vec<Point>,
        stroke_width: i32,
        stroke_color: u32,
        /// Rotation around the polyline AABB centre (radians).
        rotation: f64,
    },
    Text {
        at: Point,
        content: String,
        stroke_width: i32,
        stroke_color: u32,
    },
}

impl Shape {
    pub fn start(tool: Tool, at: Point, stroke_width: i32, stroke_color: u32, filled: bool) -> Self {
        let stroke_width = clamp_stroke_width(stroke_width);
        let stroke_color = stroke_color & 0x00FF_FFFF;
        match tool {
            Tool::Rectangle => Shape::Rect {
                a: at,
                b: at,
                stroke_width,
                stroke_color,
                filled,
                rotation: 0.0,
            },
            Tool::Line => Shape::Line {
                a: at,
                b: at,
                stroke_width,
                stroke_color,
            },
            Tool::Arrow => Shape::Arrow {
                a: at,
                b: at,
                stroke_width,
                stroke_color,
            },
            Tool::Circle => Shape::Circle {
                a: at,
                b: at,
                stroke_width,
                stroke_color,
                filled,
                rotation: 0.0,
            },
            Tool::Freehand => Shape::Freehand {
                points: vec![at],
                stroke_width,
                stroke_color,
                rotation: 0.0,
            },
            Tool::Text => Shape::Text {
                at,
                content: String::new(),
                stroke_width,
                stroke_color,
            },
        }
    }

    /// Whether this shape has a solid fill (rect / ellipse only).
    pub fn filled(&self) -> bool {
        match self {
            Shape::Rect { filled, .. } | Shape::Circle { filled, .. } => *filled,
            _ => false,
        }
    }

    pub fn stroke_width(&self) -> i32 {
        match self {
            Shape::Rect { stroke_width, .. }
            | Shape::Line { stroke_width, .. }
            | Shape::Arrow { stroke_width, .. }
            | Shape::Circle { stroke_width, .. }
            | Shape::Freehand { stroke_width, .. }
            | Shape::Text { stroke_width, .. } => *stroke_width,
        }
    }

    pub fn stroke_color(&self) -> u32 {
        match self {
            Shape::Rect { stroke_color, .. }
            | Shape::Line { stroke_color, .. }
            | Shape::Arrow { stroke_color, .. }
            | Shape::Circle { stroke_color, .. }
            | Shape::Freehand { stroke_color, .. }
            | Shape::Text { stroke_color, .. } => *stroke_color,
        }
    }

    /// Hit tolerance scales with stroke so thick shapes stay selectable.
    pub fn stroke_hit_tol(&self) -> f64 {
        let w = self.stroke_width();
        (super::handle::BORDER_HIT as f64).max(w as f64 / 2.0 + 2.0)
    }

    /// Update draft from a fixed press `origin` to the current cursor `at`.
    ///
    /// Ctrl forces a **regular** shape: square rect, 45° line/arrow, or a
    /// square ellipse box (circle). Origin stays the press corner/point.
    pub fn update_from(&mut self, origin: Point, at: Point, ctrl: bool) {
        match self {
            Shape::Rect { a, b, .. } | Shape::Circle { a, b, .. } => {
                *a = origin;
                *b = if ctrl {
                    constrain_square(origin, at)
                } else {
                    at
                };
            }
            Shape::Line { a, b, .. } | Shape::Arrow { a, b, .. } => {
                *a = origin;
                *b = if ctrl {
                    constrain_angle(origin, at)
                } else {
                    at
                };
            }
            Shape::Freehand { points, .. } => {
                if points.last().copied() != Some(at) {
                    points.push(at);
                }
            }
            Shape::Text { at: pos, .. } => {
                *pos = at;
            }
        }
    }

    pub fn is_meaningful(&self) -> bool {
        match self {
            Shape::Rect { a, b, .. }
            | Shape::Line { a, b, .. }
            | Shape::Arrow { a, b, .. }
            | Shape::Circle { a, b, .. } => a.x != b.x || a.y != b.y,
            Shape::Freehand { points, .. } => points.len() >= 2,
            Shape::Text { content, .. } => !content.is_empty(),
        }
    }

    #[allow(dead_code)]
    pub fn set_text(&mut self, content: String) {
        if let Shape::Text { content: c, .. } = self {
            *c = content;
        }
    }

    pub fn offset(&self, dx: i32, dy: i32) -> Self {
        match self {
            Shape::Rect {
                a,
                b,
                stroke_width,
                stroke_color,
                filled,
                rotation,
            } => Shape::Rect {
                a: a.offset(dx, dy),
                b: b.offset(dx, dy),
                stroke_width: *stroke_width,
                stroke_color: *stroke_color,
                filled: *filled,
                rotation: *rotation,
            },
            Shape::Line {
                a,
                b,
                stroke_width,
                stroke_color,
            } => Shape::Line {
                a: a.offset(dx, dy),
                b: b.offset(dx, dy),
                stroke_width: *stroke_width,
                stroke_color: *stroke_color,
            },
            Shape::Arrow {
                a,
                b,
                stroke_width,
                stroke_color,
            } => Shape::Arrow {
                a: a.offset(dx, dy),
                b: b.offset(dx, dy),
                stroke_width: *stroke_width,
                stroke_color: *stroke_color,
            },
            Shape::Circle {
                a,
                b,
                stroke_width,
                stroke_color,
                filled,
                rotation,
            } => Shape::Circle {
                a: a.offset(dx, dy),
                b: b.offset(dx, dy),
                stroke_width: *stroke_width,
                stroke_color: *stroke_color,
                filled: *filled,
                rotation: *rotation,
            },
            Shape::Freehand {
                points,
                stroke_width,
                stroke_color,
                rotation,
            } => Shape::Freehand {
                points: points.iter().map(|p| p.offset(dx, dy)).collect(),
                stroke_width: *stroke_width,
                stroke_color: *stroke_color,
                rotation: *rotation,
            },
            Shape::Text {
                at,
                content,
                stroke_width,
                stroke_color,
            } => Shape::Text {
                at: at.offset(dx, dy),
                content: content.clone(),
                stroke_width: *stroke_width,
                stroke_color: *stroke_color,
            },
        }
    }

    /// Rect / ellipse / freehand support a rotate grip.
    pub fn supports_rotation(&self) -> bool {
        matches!(
            self,
            Shape::Rect { .. } | Shape::Circle { .. } | Shape::Freehand { .. }
        )
    }

    pub fn rotation(&self) -> f64 {
        match self {
            Shape::Rect { rotation, .. }
            | Shape::Circle { rotation, .. }
            | Shape::Freehand { rotation, .. } => *rotation,
            _ => 0.0,
        }
    }

    pub fn set_rotation(&mut self, rotation: f64) {
        match self {
            Shape::Rect { rotation: r, .. }
            | Shape::Circle { rotation: r, .. }
            | Shape::Freehand { rotation: r, .. } => {
                *r = normalize_angle(rotation);
            }
            _ => {}
        }
    }

    /// Prefer stroke hit for move (vs AABB border), e.g. freehand / filled / rotated.
    pub fn prefers_stroke_body_hit(&self) -> bool {
        matches!(self, Shape::Freehand { .. }) || self.filled() || self.is_rotated()
    }

    pub fn is_rotated(&self) -> bool {
        self.rotation().abs() > 1e-6
    }

    /// Centre of the local AABB (desktop coords before rotation).
    pub fn center_f(&self) -> Option<(f64, f64)> {
        let bounds = self.rect_bounds()?;
        Some((
            bounds.x as f64 + bounds.width as f64 / 2.0,
            bounds.y as f64 + bounds.height as f64 / 2.0,
        ))
    }

    pub fn local_to_world_f(&self, x: f64, y: f64) -> (f64, f64) {
        let Some((cx, cy)) = self.center_f() else {
            return (x, y);
        };
        let theta = self.rotation();
        if theta.abs() <= 1e-6 {
            return (x, y);
        }
        let (s, c) = theta.sin_cos();
        let dx = x - cx;
        let dy = y - cy;
        (cx + dx * c - dy * s, cy + dx * s + dy * c)
    }

    pub fn world_to_local_f(&self, x: f64, y: f64) -> (f64, f64) {
        let Some((cx, cy)) = self.center_f() else {
            return (x, y);
        };
        Self::world_to_local_about(x, y, cx, cy, self.rotation())
    }

    pub fn world_to_local_about(x: f64, y: f64, cx: f64, cy: f64, rotation: f64) -> (f64, f64) {
        if rotation.abs() <= 1e-6 {
            return (x, y);
        }
        let (s, c) = (-rotation).sin_cos();
        let dx = x - cx;
        let dy = y - cy;
        (cx + dx * c - dy * s, cy + dx * s + dy * c)
    }

    pub fn local_to_world(&self, p: (i32, i32)) -> (i32, i32) {
        let (x, y) = self.local_to_world_f(p.0 as f64, p.1 as f64);
        (x.round() as i32, y.round() as i32)
    }

    pub fn world_to_local(&self, p: (i32, i32)) -> (i32, i32) {
        let (x, y) = self.world_to_local_f(p.0 as f64, p.1 as f64);
        (x.round() as i32, y.round() as i32)
    }

    /// Four corners of the local AABB mapped to world (NW, NE, SE, SW).
    pub fn rotated_corners(&self) -> Option<[Point; 4]> {
        let bounds = self.rect_bounds()?;
        let left = bounds.x;
        let top = bounds.y;
        let right = bounds.x + bounds.width as i32;
        let bottom = bounds.y + bounds.height as i32;
        let pts = [
            (left, top),
            (right, top),
            (right, bottom),
            (left, bottom),
        ];
        Some(pts.map(|p| {
            let (x, y) = self.local_to_world(p);
            Point::new(x, y)
        }))
    }

    /// World position of a resize grip (local handle centre, then rotated).
    pub fn handle_center_world(&self, handle: super::handle::RectHandle) -> Option<(i32, i32)> {
        let bounds = self.rect_bounds()?;
        let local = handle.center(bounds);
        Some(self.local_to_world(local))
    }

    /// Rotate grip above the mid-top edge, along local −Y after rotation.
    pub fn rotate_handle_pos(&self) -> Option<(i32, i32)> {
        let bounds = self.rect_bounds()?;
        let mx = bounds.x + (bounds.width as i32) / 2;
        let top = bounds.y;
        let local = (mx, top - super::handle::ROTATE_HANDLE_OFFSET);
        Some(self.local_to_world(local))
    }

    pub fn endpoints(&self) -> Option<(Point, Point)> {
        match self {
            Shape::Rect { a, b, .. }
            | Shape::Line { a, b, .. }
            | Shape::Arrow { a, b, .. }
            | Shape::Circle { a, b, .. } => Some((*a, *b)),
            _ => None,
        }
    }

    /// Axis-aligned bounds for rectangle / ellipse / freehand chrome.
    pub fn rect_bounds(&self) -> Option<MonitorRect> {
        match self {
            Shape::Rect { a, b, .. } | Shape::Circle { a, b, .. } => {
                let left = a.x.min(b.x);
                let top = a.y.min(b.y);
                let right = a.x.max(b.x);
                let bottom = a.y.max(b.y);
                Some(MonitorRect {
                    x: left,
                    y: top,
                    width: (right - left).max(0) as u32,
                    height: (bottom - top).max(0) as u32,
                })
            }
            Shape::Freehand { points, .. } => points_bounds(points),
            _ => None,
        }
    }

    pub fn set_rect_bounds(&mut self, rect: MonitorRect) {
        match self {
            Shape::Rect { a, b, .. } | Shape::Circle { a, b, .. } => {
                *a = Point::new(rect.x, rect.y);
                *b = Point::new(rect.x + rect.width as i32, rect.y + rect.height as i32);
            }
            Shape::Freehand { points, .. } => {
                let src = points.clone();
                *points = scale_points_to_bounds(&src, rect);
            }
            _ => {}
        }
    }

    /// Scale freehand from a frozen source polyline into `rect` (stable across drag frames).
    pub fn set_freehand_from_scaled(&mut self, src: &[Point], rect: MonitorRect) {
        if let Shape::Freehand { points, .. } = self {
            *points = scale_points_to_bounds(src, rect);
        }
    }

    pub fn translate_in_place(&mut self, dx: i32, dy: i32) {
        match self {
            Shape::Rect { a, b, .. }
            | Shape::Line { a, b, .. }
            | Shape::Arrow { a, b, .. }
            | Shape::Circle { a, b, .. } => {
                *a = a.offset(dx, dy);
                *b = b.offset(dx, dy);
            }
            Shape::Freehand { points, .. } => {
                for p in points {
                    *p = p.offset(dx, dy);
                }
            }
            Shape::Text { at, .. } => {
                *at = at.offset(dx, dy);
            }
        }
    }

    pub fn set_endpoint(&mut self, which: Endpoint, at: Point, ctrl: bool) {
        match self {
            Shape::Line { a, b, .. } | Shape::Arrow { a, b, .. } => match which {
                Endpoint::A => {
                    *a = if ctrl { constrain_angle(*b, at) } else { at };
                }
                Endpoint::B => {
                    *b = if ctrl { constrain_angle(*a, at) } else { at };
                }
            },
            _ => {}
        }
    }

    pub fn hit_endpoint(&self, at: (i32, i32)) -> Option<Endpoint> {
        let hit = super::handle::HANDLE_HIT;
        match self {
            Shape::Line { a, b, .. } | Shape::Arrow { a, b, .. } => {
                if (at.0 - a.x).abs() <= hit && (at.1 - a.y).abs() <= hit {
                    return Some(Endpoint::A);
                }
                if (at.0 - b.x).abs() <= hit && (at.1 - b.y).abs() <= hit {
                    return Some(Endpoint::B);
                }
                None
            }
            _ => None,
        }
    }

    /// Pointer hit: filled rect/ellipse use solid interior; otherwise stroke-only.
    pub fn hits_stroke(&self, at: (i32, i32)) -> bool {
        let tol = self.stroke_hit_tol();
        let pad = tol.ceil() as i32;
        match self {
            Shape::Rect { filled, .. } => {
                let local = self.world_to_local(at);
                if *filled {
                    self.rect_bounds()
                        .is_some_and(|r| r.contains_point(local.0, local.1))
                } else {
                    self.rect_bounds()
                        .is_some_and(|r| super::handle::hit_border_pad(r, local, pad))
                }
            }
            Shape::Line { a, b, .. } | Shape::Arrow { a, b, .. } => {
                dist_point_to_segment(at, *a, *b) <= tol
            }
            Shape::Circle { filled, .. } => {
                let local = self.world_to_local(at);
                if *filled {
                    self.rect_bounds()
                        .is_some_and(|r| hit_ellipse_interior(r, local))
                } else {
                    self.rect_bounds()
                        .is_some_and(|r| hit_ellipse_stroke(r, local, tol))
                }
            }
            Shape::Freehand { points, .. } => {
                if points.len() < 2 {
                    return false;
                }
                let local = self.world_to_local(at);
                points.windows(2).any(|w| dist_point_to_segment(local, w[0], w[1]) <= tol)
            }
            _ => false,
        }
    }

    /// Hit the rotate grip (rect / ellipse only).
    pub fn hit_rotate_handle(&self, at: (i32, i32)) -> bool {
        if !self.supports_rotation() {
            return false;
        }
        let Some((hx, hy)) = self.rotate_handle_pos() else {
            return false;
        };
        (at.0 - hx).abs() <= super::handle::HANDLE_HIT
            && (at.1 - hy).abs() <= super::handle::HANDLE_HIT
    }

    /// Hit a resize grip in world space (accounts for rotation).
    pub fn hit_rect_handle(&self, at: (i32, i32)) -> Option<super::handle::RectHandle> {
        let bounds = self.rect_bounds()?;
        if !self.is_rotated() {
            return super::handle::hit_handle(bounds, at);
        }
        for handle in super::handle::RectHandle::ALL {
            let Some((hx, hy)) = self.handle_center_world(handle) else {
                continue;
            };
            if (at.0 - hx).abs() <= super::handle::HANDLE_HIT
                && (at.1 - hy).abs() <= super::handle::HANDLE_HIT
            {
                return Some(handle);
            }
        }
        None
    }

    pub fn is_too_small(&self) -> bool {
        match self {
            Shape::Rect { .. } | Shape::Circle { .. } | Shape::Freehand { .. } => self
                .rect_bounds()
                .is_some_and(|b| b.width < 2 || b.height < 2),
            Shape::Line { a, b, .. } | Shape::Arrow { a, b, .. } => {
                (a.x - b.x).abs() < 2 && (a.y - b.y).abs() < 2
            }
            _ => false,
        }
    }

    /// Polyline points mapped into world space (applies rotation).
    pub fn freehand_world_points(&self) -> Option<Vec<Point>> {
        match self {
            Shape::Freehand { points, .. } => {
                if self.is_rotated() {
                    Some(
                        points
                            .iter()
                            .map(|p| {
                                let (x, y) = self.local_to_world((p.x, p.y));
                                Point::new(x, y)
                            })
                            .collect(),
                    )
                } else {
                    Some(points.clone())
                }
            }
            _ => None,
        }
    }
}

fn points_bounds(points: &[Point]) -> Option<MonitorRect> {
    let mut iter = points.iter();
    let first = iter.next()?;
    let mut left = first.x;
    let mut right = first.x;
    let mut top = first.y;
    let mut bottom = first.y;
    for p in iter {
        left = left.min(p.x);
        right = right.max(p.x);
        top = top.min(p.y);
        bottom = bottom.max(p.y);
    }
    Some(MonitorRect {
        x: left,
        y: top,
        width: (right - left).max(0) as u32,
        height: (bottom - top).max(0) as u32,
    })
}

fn scale_points_to_bounds(src: &[Point], rect: MonitorRect) -> Vec<Point> {
    let Some(old) = points_bounds(src) else {
        return src.to_vec();
    };
    let ox = old.x as f64;
    let oy = old.y as f64;
    let ow = old.width as f64;
    let oh = old.height as f64;
    let nx = rect.x as f64;
    let ny = rect.y as f64;
    let nw = rect.width as f64;
    let nh = rect.height as f64;
    src.iter()
        .map(|p| {
            let x = if ow < 1.0 {
                nx + nw * 0.5
            } else {
                nx + (p.x as f64 - ox) / ow * nw
            };
            let y = if oh < 1.0 {
                ny + nh * 0.5
            } else {
                ny + (p.y as f64 - oy) / oh * nh
            };
            Point::new(x.round() as i32, y.round() as i32)
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endpoint {
    A,
    B,
}

fn hit_ellipse_stroke(bounds: MonitorRect, at: (i32, i32), tol: f64) -> bool {
    let rx = bounds.width as f64 / 2.0;
    let ry = bounds.height as f64 / 2.0;
    if rx < 1.0 || ry < 1.0 {
        return false;
    }
    let cx = bounds.x as f64 + rx;
    let cy = bounds.y as f64 + ry;
    let nx = (at.0 as f64 - cx) / rx;
    let ny = (at.1 as f64 - cy) / ry;
    let d = (nx * nx + ny * ny).sqrt();
    // Scale unit-circle distance error back to roughly pixels.
    (d - 1.0).abs() * rx.min(ry) <= tol
}

fn hit_ellipse_interior(bounds: MonitorRect, at: (i32, i32)) -> bool {
    let rx = bounds.width as f64 / 2.0;
    let ry = bounds.height as f64 / 2.0;
    if rx < 1.0 || ry < 1.0 {
        return bounds.contains_point(at.0, at.1);
    }
    let cx = bounds.x as f64 + rx;
    let cy = bounds.y as f64 + ry;
    let nx = (at.0 as f64 - cx) / rx;
    let ny = (at.1 as f64 - cy) / ry;
    nx * nx + ny * ny <= 1.0
}

fn dist_point_to_segment(p: (i32, i32), a: Point, b: Point) -> f64 {
    let px = p.0 as f64;
    let py = p.1 as f64;
    let ax = a.x as f64;
    let ay = a.y as f64;
    let bx = b.x as f64;
    let by = b.y as f64;
    let dx = bx - ax;
    let dy = by - ay;
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-6 {
        let ex = px - ax;
        let ey = py - ay;
        return (ex * ex + ey * ey).sqrt();
    }
    let t = ((px - ax) * dx + (py - ay) * dy) / len2;
    let t = t.clamp(0.0, 1.0);
    let qx = ax + t * dx;
    let qy = ay + t * dy;
    let ex = px - qx;
    let ey = py - qy;
    (ex * ex + ey * ey).sqrt()
}

/// Public helper used by callers that want constrained endpoints.
#[allow(dead_code)]
pub fn constrain_end(tool: Tool, start: Point, current: Point, ctrl: bool) -> Point {
    if !ctrl {
        return current;
    }
    match tool {
        Tool::Rectangle | Tool::Circle => constrain_square(start, current),
        Tool::Line | Tool::Arrow => constrain_angle(start, current),
        _ => current,
    }
}

fn constrain_square(a: Point, b: Point) -> Point {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let side = dx.abs().max(dy.abs());
    Point::new(a.x + dx.signum() * side, a.y + dy.signum() * side)
}

pub fn snap_rotation(radians: f64) -> f64 {
    let step = 15.0_f64.to_radians();
    normalize_angle((radians / step).round() * step)
}

fn normalize_angle(radians: f64) -> f64 {
    let mut a = radians % (std::f64::consts::PI * 2.0);
    if a > std::f64::consts::PI {
        a -= std::f64::consts::PI * 2.0;
    } else if a < -std::f64::consts::PI {
        a += std::f64::consts::PI * 2.0;
    }
    a
}

fn constrain_angle(a: Point, b: Point) -> Point {
    let dx = (b.x - a.x) as f64;
    let dy = (b.y - a.y) as f64;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return b;
    }
    let angle = dy.atan2(dx);
    // Snap to 45° increments.
    let step = std::f64::consts::FRAC_PI_4;
    let snapped = (angle / step).round() * step;
    Point::new(
        a.x + (snapped.cos() * len).round() as i32,
        a.y + (snapped.sin() * len).round() as i32,
    )
}
