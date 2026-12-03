//! Rasterize shapes onto softbuffer (xRGB) or BGRA buffers.

use super::shape::{Point, Shape};
use super::{COLOR_RED_BGRA, COLOR_RED_XRGB};

pub fn draw_shape_xrgb(buf: &mut [u32], width: u32, height: u32, shape: &Shape) {
    let sw = shape.stroke_width().max(1);
    match shape {
        Shape::Rect { a, b, .. } => stroke_rect(buf, width, height, *a, *b, sw, COLOR_RED_XRGB),
        Shape::Line { a, b, .. } => stroke_line(buf, width, height, *a, *b, sw, COLOR_RED_XRGB),
        Shape::Arrow { a, b, .. } => {
            stroke_line(buf, width, height, *a, *b, sw, COLOR_RED_XRGB);
            stroke_arrow_head(buf, width, height, *a, *b, sw, COLOR_RED_XRGB);
        }
        Shape::Circle { a, b, .. } => {
            stroke_ellipse(buf, width, height, *a, *b, sw, COLOR_RED_XRGB)
        }
        Shape::Freehand { points, .. } => {
            for w in points.windows(2) {
                stroke_line(buf, width, height, w[0], w[1], sw, COLOR_RED_XRGB);
            }
        }
        Shape::Text { at, content, .. } => {
            stroke_text_placeholder(buf, width, height, *at, content, COLOR_RED_XRGB);
        }
    }
}

/// Composite committed (+ optional draft) shapes onto a BGRA crop (editor / Ctrl+C).
pub fn composite_shapes_bgra(base: &mut crate::capture::BgraImage, shapes: &[Shape]) {
    let w = base.width;
    let h = base.height;
    let mut xrgb = vec![0u32; (w * h) as usize];
    // Convert existing pixels so we can reuse xrgb stroke helpers, then write back.
    for (i, px) in base.bytes.chunks_exact(4).enumerate() {
        xrgb[i] = (u32::from(px[2]) << 16) | (u32::from(px[1]) << 8) | u32::from(px[0]);
    }
    for shape in shapes {
        draw_shape_xrgb(&mut xrgb, w, h, shape);
    }
    for (i, color) in xrgb.iter().enumerate() {
        let o = i * 4;
        base.bytes[o] = (*color & 0xFF) as u8;
        base.bytes[o + 1] = ((*color >> 8) & 0xFF) as u8;
        base.bytes[o + 2] = ((*color >> 16) & 0xFF) as u8;
        base.bytes[o + 3] = 0xFF;
    }
}

/// Draw a horizontal demo stroke of thickness `sw`, capped to `max_w` pixels wide.
pub fn stroke_demo_h(
    buf: &mut [u32],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    max_w: i32,
    sw: i32,
    color: u32,
) {
    let sw = sw.max(1);
    let draw_w = max_w.max(1);
    let half = sw / 2;
    for dx in 0..draw_w {
        for dy in -half..=half {
            put(buf, width, height, x + dx, y + dy, color);
        }
    }
}

/// Blit a short ASCII string with the 5×7 bitmap font (digits / letters / `px`).
pub fn draw_bitmap_text(
    buf: &mut [u32],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    text: &str,
    color: u32,
) {
    let mut cx = x;
    for ch in text.chars().take(16) {
        draw_glyph(buf, width, height, cx, y, ch, color);
        cx += 6;
    }
}

pub fn bitmap_text_width(text: &str) -> i32 {
    (text.chars().take(16).count() as i32) * 6
}

fn put(buf: &mut [u32], width: u32, height: u32, x: i32, y: i32, color: u32) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as u32 * width + x as u32) as usize;
    if i < buf.len() {
        buf[i] = color;
    }
}

fn thick(buf: &mut [u32], width: u32, height: u32, x: i32, y: i32, sw: i32, color: u32) {
    let t = (sw.max(1)) / 2;
    for dy in -t..=t {
        for dx in -t..=t {
            put(buf, width, height, x + dx, y + dy, color);
        }
    }
}

fn stroke_line(
    buf: &mut [u32],
    width: u32,
    height: u32,
    a: Point,
    b: Point,
    sw: i32,
    color: u32,
) {
    let mut x0 = a.x;
    let mut y0 = a.y;
    let x1 = b.x;
    let y1 = b.y;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        thick(buf, width, height, x0, y0, sw, color);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

fn stroke_rect(
    buf: &mut [u32],
    width: u32,
    height: u32,
    a: Point,
    b: Point,
    sw: i32,
    color: u32,
) {
    let left = a.x.min(b.x);
    let right = a.x.max(b.x);
    let top = a.y.min(b.y);
    let bottom = a.y.max(b.y);
    for x in left..=right {
        thick(buf, width, height, x, top, sw, color);
        thick(buf, width, height, x, bottom, sw, color);
    }
    for y in top..=bottom {
        thick(buf, width, height, left, y, sw, color);
        thick(buf, width, height, right, y, sw, color);
    }
}

/// Midpoint ellipse algorithm — draws the oval inscribed in the box `a`…`b`.
fn stroke_ellipse(
    buf: &mut [u32],
    width: u32,
    height: u32,
    a: Point,
    b: Point,
    sw: i32,
    color: u32,
) {
    let left = a.x.min(b.x);
    let right = a.x.max(b.x);
    let top = a.y.min(b.y);
    let bottom = a.y.max(b.y);
    let rx = ((right - left) / 2).max(0);
    let ry = ((bottom - top) / 2).max(0);
    if rx == 0 && ry == 0 {
        thick(buf, width, height, left, top, sw, color);
        return;
    }
    let cx = left + rx;
    let cy = top + ry;
    let rx2 = (rx as i64) * (rx as i64);
    let ry2 = (ry as i64) * (ry as i64);
    if rx2 == 0 || ry2 == 0 {
        stroke_line(
            buf,
            width,
            height,
            Point::new(left, top),
            Point::new(right, bottom),
            sw,
            color,
        );
        return;
    }

    let mut x: i64 = 0;
    let mut y: i64 = ry as i64;
    let mut px: i64 = 0;
    let mut py: i64 = 2 * rx2 * y;
    let mut p: i64 = ry2 - (rx2 * y) + (rx2 / 4);

    plot4(buf, width, height, cx, cy, x as i32, y as i32, sw, color);
    while px < py {
        x += 1;
        px += 2 * ry2;
        if p < 0 {
            p += ry2 + px;
        } else {
            y -= 1;
            py -= 2 * rx2;
            p += ry2 + px - py;
        }
        plot4(buf, width, height, cx, cy, x as i32, y as i32, sw, color);
    }

    p = ry2 * (x + 1) * (x + 1) + rx2 * (y - 1) * (y - 1) - rx2 * ry2;
    while y >= 0 {
        y -= 1;
        py -= 2 * rx2;
        if p > 0 {
            p += rx2 - py;
        } else {
            x += 1;
            px += 2 * ry2;
            p += rx2 - py + px;
        }
        plot4(buf, width, height, cx, cy, x as i32, y as i32, sw, color);
    }
}

fn plot4(
    buf: &mut [u32],
    width: u32,
    height: u32,
    cx: i32,
    cy: i32,
    x: i32,
    y: i32,
    sw: i32,
    color: u32,
) {
    thick(buf, width, height, cx + x, cy + y, sw, color);
    thick(buf, width, height, cx - x, cy + y, sw, color);
    thick(buf, width, height, cx + x, cy - y, sw, color);
    thick(buf, width, height, cx - x, cy - y, sw, color);
}

fn stroke_arrow_head(
    buf: &mut [u32],
    width: u32,
    height: u32,
    a: Point,
    b: Point,
    sw: i32,
    color: u32,
) {
    let dx = (b.x - a.x) as f64;
    let dy = (b.y - a.y) as f64;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let scale = (sw as f64 / 3.0).max(1.0);
    let head = 14.0 * scale;
    let wing = 7.0 * scale;
    let bx = b.x as f64 - ux * head;
    let by = b.y as f64 - uy * head;
    let lx = bx - uy * wing;
    let ly = by + ux * wing;
    let rx = bx + uy * wing;
    let ry = by - ux * wing;
    stroke_line(
        buf,
        width,
        height,
        b,
        Point::new(lx.round() as i32, ly.round() as i32),
        sw,
        color,
    );
    stroke_line(
        buf,
        width,
        height,
        b,
        Point::new(rx.round() as i32, ry.round() as i32),
        sw,
        color,
    );
}

fn stroke_text_placeholder(
    buf: &mut [u32],
    width: u32,
    height: u32,
    at: Point,
    content: &str,
    color: u32,
) {
    draw_bitmap_text(buf, width, height, at.x, at.y, content, color);
}

fn draw_glyph(buf: &mut [u32], width: u32, height: u32, x: i32, y: i32, ch: char, color: u32) {
    let rows: [u8; 7] = glyph_rows(ch);
    for (row, bits) in rows.iter().enumerate() {
        for col in 0..5 {
            if bits & (1 << (4 - col)) != 0 {
                put(buf, width, height, x + col, y + row as i32, color);
            }
        }
    }
}

fn glyph_rows(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        ' ' => [0; 7],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        _ => [0b11111, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11111],
    }
}

#[allow(dead_code)]
fn _red_bgra() -> [u8; 4] {
    COLOR_RED_BGRA
}
