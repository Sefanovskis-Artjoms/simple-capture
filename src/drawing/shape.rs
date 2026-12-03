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
    },
    Line {
        a: Point,
        b: Point,
        stroke_width: i32,
    },
    Arrow {
        a: Point,
        b: Point,
        stroke_width: i32,
    },
    /// Ellipse inscribed in the axis-aligned box from corner `a` to corner `b`
    /// (Paint-style). Ctrl while drawing squares the box → circle.
    Circle {
        a: Point,
        b: Point,
        stroke_width: i32,
    },
    Freehand {
        points: Vec<Point>,
        stroke_width: i32,
    },
    Text {
        at: Point,
        content: String,
        stroke_width: i32,
    },
}

impl Shape {
    pub fn start(tool: Tool, at: Point, stroke_width: i32) -> Self {
        let stroke_width = clamp_stroke_width(stroke_width);
        match tool {
            Tool::Rectangle => Shape::Rect {
                a: at,
                b: at,
                stroke_width,
            },
            Tool::Line => Shape::Line {
                a: at,
                b: at,
                stroke_width,
            },
            Tool::Arrow => Shape::Arrow {
                a: at,
                b: at,
                stroke_width,
            },
            Tool::Circle => Shape::Circle {
                a: at,
                b: at,
                stroke_width,
            },
            Tool::Freehand => Shape::Freehand {
                points: vec![at],
                stroke_width,
            },
            Tool::Text => Shape::Text {
                at,
                content: String::new(),
                stroke_width,
            },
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
            } => Shape::Rect {
                a: a.offset(dx, dy),
                b: b.offset(dx, dy),
                stroke_width: *stroke_width,
            },
            Shape::Line {
                a,
                b,
                stroke_width,
            } => Shape::Line {
                a: a.offset(dx, dy),
                b: b.offset(dx, dy),
                stroke_width: *stroke_width,
            },
            Shape::Arrow {
                a,
                b,
                stroke_width,
            } => Shape::Arrow {
                a: a.offset(dx, dy),
                b: b.offset(dx, dy),
                stroke_width: *stroke_width,
            },
            Shape::Circle {
                a,
                b,
                stroke_width,
            } => Shape::Circle {
                a: a.offset(dx, dy),
                b: b.offset(dx, dy),
                stroke_width: *stroke_width,
            },
            Shape::Freehand {
                points,
                stroke_width,
            } => Shape::Freehand {
                points: points.iter().map(|p| p.offset(dx, dy)).collect(),
                stroke_width: *stroke_width,
            },
            Shape::Text {
                at,
                content,
                stroke_width,
            } => Shape::Text {
                at: at.offset(dx, dy),
                content: content.clone(),
                stroke_width: *stroke_width,
            },
        }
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

    /// Axis-aligned bounds for rectangle / ellipse chrome.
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
            _ => None,
        }
    }

    pub fn set_rect_bounds(&mut self, rect: MonitorRect) {
        match self {
            Shape::Rect { a, b, .. } | Shape::Circle { a, b, .. } => {
                *a = Point::new(rect.x, rect.y);
                *b = Point::new(rect.x + rect.width as i32, rect.y + rect.height as i32);
            }
            _ => {}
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

    /// Pointer hit for stroke-only shapes (rect border / line / ellipse outline).
    pub fn hits_stroke(&self, at: (i32, i32)) -> bool {
        let tol = self.stroke_hit_tol();
        let pad = tol.ceil() as i32;
        match self {
            Shape::Rect { .. } => self
                .rect_bounds()
                .is_some_and(|r| super::handle::hit_border_pad(r, at, pad)),
            Shape::Line { a, b, .. } | Shape::Arrow { a, b, .. } => {
                dist_point_to_segment(at, *a, *b) <= tol
            }
            Shape::Circle { .. } => self
                .rect_bounds()
                .is_some_and(|r| hit_ellipse_stroke(r, at, tol)),
            _ => false,
        }
    }

    pub fn is_too_small(&self) -> bool {
        match self {
            Shape::Rect { .. } | Shape::Circle { .. } => self
                .rect_bounds()
                .is_some_and(|b| b.width < 2 || b.height < 2),
            Shape::Line { a, b, .. } | Shape::Arrow { a, b, .. } => {
                (a.x - b.x).abs() < 2 && (a.y - b.y).abs() < 2
            }
            _ => false,
        }
    }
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
