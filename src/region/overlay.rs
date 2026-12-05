//! Softbuffer freeze overlay with selection punch-through (+ optional drawings).

use std::num::NonZeroU32;
use std::sync::Arc;

use softbuffer::{Context, Surface};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{CursorIcon, Window, WindowId, WindowLevel};

use crate::capture::{bgra_to_xrgb, BgraImage, MonitorRect};

use super::selection::{Handle, HANDLE_DRAW_SIZE};

#[cfg(feature = "drawing")]
use crate::drawing::{draw_shape_xrgb, RectHandle, Shape, UiTool};
#[cfg(feature = "drawing")]
use super::palette::{self, ToolPalette};

const BRIGHTNESS: u16 = 55;

struct OverlayWindow {
    window: Arc<Window>,
    surface: Surface<Arc<Window>, Arc<Window>>,
    _context: Context<Arc<Window>>,
    /// Dimmed full-monitor softbuffer pixels.
    dimmed: Vec<u32>,
    /// Undimmed source for punch-through.
    source: BgraImage,
    origin: (i32, i32),
    width: u32,
    height: u32,
}

pub struct RegionOverlay {
    windows: Vec<OverlayWindow>,
}

impl RegionOverlay {
    pub fn show(
        event_loop: &ActiveEventLoop,
        parts: &[(i32, i32, BgraImage)],
    ) -> Result<Self, String> {
        let mut windows = Vec::with_capacity(parts.len());
        for (x, y, image) in parts {
            let rect = MonitorRect {
                x: *x,
                y: *y,
                width: image.width,
                height: image.height,
            };
            if rect.width == 0 || rect.height == 0 {
                continue;
            }
            windows.push(create_window(event_loop, &rect, image)?);
        }
        if windows.is_empty() {
            return Err("No region overlay windows created".to_owned());
        }
        windows[0].window.focus_window();
        for w in &windows {
            w.window.request_redraw();
        }
        Ok(Self { windows })
    }

    pub fn contains(&self, id: WindowId) -> bool {
        self.windows.iter().any(|w| w.window.id() == id)
    }

    pub fn window_ids(&self) -> Vec<WindowId> {
        self.windows.iter().map(|w| w.window.id()).collect()
    }

    pub fn origin_of(&self, id: WindowId) -> Option<(i32, i32)> {
        self.windows
            .iter()
            .find(|w| w.window.id() == id)
            .map(|w| w.origin)
    }

    pub fn desktop_bounds(&self) -> MonitorRect {
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for w in &self.windows {
            min_x = min_x.min(w.origin.0);
            min_y = min_y.min(w.origin.1);
            max_x = max_x.max(w.origin.0 + w.width as i32);
            max_y = max_y.max(w.origin.1 + w.height as i32);
        }
        if min_x == i32::MAX {
            return MonitorRect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            };
        }
        MonitorRect {
            x: min_x,
            y: min_y,
            width: (max_x - min_x) as u32,
            height: (max_y - min_y) as u32,
        }
    }

    pub fn set_cursor(&self, icon: CursorIcon) {
        for w in &self.windows {
            w.window.set_cursor(icon);
        }
    }

    pub fn paint_id(
        &mut self,
        id: WindowId,
        selection: Option<MonitorRect>,
        #[cfg(feature = "drawing")] shapes: &[&Shape],
        #[cfg(feature = "drawing")] selected: Option<&Shape>,
        #[cfg(feature = "drawing")] palette: Option<(&ToolPalette, UiTool, i32, u32, bool)>,
    ) {
        let Some(win) = self.windows.iter_mut().find(|w| w.window.id() == id) else {
            return;
        };
        #[cfg(feature = "drawing")]
        paint_window(win, selection, shapes, selected, palette);
        #[cfg(not(feature = "drawing"))]
        paint_window(win, selection);
    }
}

fn paint_window(
    win: &mut OverlayWindow,
    selection: Option<MonitorRect>,
    #[cfg(feature = "drawing")] shapes: &[&Shape],
    #[cfg(feature = "drawing")] selected: Option<&Shape>,
    #[cfg(feature = "drawing")] palette: Option<(&ToolPalette, UiTool, i32, u32, bool)>,
) {
    let Some(width) = NonZeroU32::new(win.width) else {
        return;
    };
    let Some(height) = NonZeroU32::new(win.height) else {
        return;
    };
    if win.surface.resize(width, height).is_err() {
        return;
    }

    let dimmed = win.dimmed.clone();
    let origin = win.origin;
    let win_w = win.width;
    let win_h = win.height;
    let source = win.source.clone();

    let Ok(mut buffer) = win.surface.buffer_mut() else {
        return;
    };
    if buffer.len() != dimmed.len() {
        return;
    }
    buffer.copy_from_slice(&dimmed);

    if let Some(sel) = selection {
        punch_through(&source, origin, win_w, &mut buffer, sel);
        stroke_selection_border(&mut buffer, win_w, win_h, origin, sel);
        stroke_selection_handles(&mut buffer, win_w, win_h, origin, sel);
    }

    #[cfg(feature = "drawing")]
    {
        for shape in shapes {
            draw_shape_desktop(origin, win_w, win_h, &mut buffer, shape);
        }
        if let Some(shape) = selected {
            stroke_selected_shape_chrome(&mut buffer, win_w, win_h, origin, shape);
        }
        if let Some((pal, tool, stroke_width, stroke_color, fill_enabled)) = palette {
            palette::paint_palette(
                &mut buffer,
                win_w,
                win_h,
                origin,
                pal,
                tool,
                stroke_width,
                stroke_color,
                fill_enabled,
            );
        }
    }

    let _ = buffer.present();
}

fn punch_through(
    source: &BgraImage,
    origin: (i32, i32),
    win_w: u32,
    buffer: &mut [u32],
    sel: MonitorRect,
) {
    let left = sel.x.max(origin.0);
    let top = sel.y.max(origin.1);
    let right = (sel.x + sel.width as i32).min(origin.0 + source.width as i32);
    let bottom = (sel.y + sel.height as i32).min(origin.1 + source.height as i32);
    if right <= left || bottom <= top {
        return;
    }
    for py in top..bottom {
        for px in left..right {
            let sx = (px - origin.0) as u32;
            let sy = (py - origin.1) as u32;
            if let Some([b, g, r, _]) = source.pixel(sx, sy) {
                let i = (sy * win_w + sx) as usize;
                if i < buffer.len() {
                    buffer[i] = (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
                }
            }
        }
    }
}

fn stroke_selection_border(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    origin: (i32, i32),
    sel: MonitorRect,
) {
    let color = 0x00FF_FFFF;
    let left = sel.x - origin.0;
    let top = sel.y - origin.1;
    let right = left + sel.width as i32 - 1;
    let bottom = top + sel.height as i32 - 1;
    for x in left..=right {
        put(buffer, width, height, x, top, color);
        put(buffer, width, height, x, bottom, color);
    }
    for y in top..=bottom {
        put(buffer, width, height, left, y, color);
        put(buffer, width, height, right, y, color);
    }
}

fn stroke_selection_handles(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    origin: (i32, i32),
    sel: MonitorRect,
) {
    let fill = 0x00FF_FFFF;
    let half = HANDLE_DRAW_SIZE / 2;
    for handle in Handle::ALL {
        let (hx, hy) = handle.center(sel);
        let cx = hx - origin.0;
        let cy = hy - origin.1;
        for dy in -half..=half {
            for dx in -half..=half {
                put(buffer, width, height, cx + dx, cy + dy, fill);
            }
        }
    }
}

#[cfg(feature = "drawing")]
fn stroke_selected_shape_chrome(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    origin: (i32, i32),
    shape: &Shape,
) {
    let fill = 0x00FF_D0_40;
    let half = HANDLE_DRAW_SIZE / 2;
    if shape.rect_bounds().is_some() {
        for handle in RectHandle::ALL {
            if let Some((hx, hy)) = shape.handle_center_world(handle) {
                fill_handle(
                    buffer,
                    width,
                    height,
                    hx - origin.0,
                    hy - origin.1,
                    half,
                    fill,
                );
            }
        }
        if let Some((hx, hy)) = shape.rotate_handle_pos() {
            paint_rotate_icon(
                buffer,
                width,
                height,
                hx - origin.0,
                hy - origin.1,
                fill,
            );
        }
    } else if let Some((a, b)) = shape.endpoints() {
        fill_handle(
            buffer,
            width,
            height,
            a.x - origin.0,
            a.y - origin.1,
            half,
            fill,
        );
        fill_handle(
            buffer,
            width,
            height,
            b.x - origin.0,
            b.y - origin.1,
            half,
            fill,
        );
    }
}

#[cfg(feature = "drawing")]
fn fill_handle(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    cx: i32,
    cy: i32,
    half: i32,
    fill: u32,
) {
    for dy in -half..=half {
        for dx in -half..=half {
            put(buffer, width, height, cx + dx, cy + dy, fill);
        }
    }
}

/// Reload / refresh arrow for the rotate grip (stays screen-upright).
/// Bitmap traced from the rotate-right asset (clockwise, arrowhead at top-right).
#[cfg(feature = "drawing")]
fn paint_rotate_icon(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    cx: i32,
    cy: i32,
    color: u32,
) {
    const ROWS: [&str; 16] = [
        ".....######.....",
        "...##########.##",
        "..###......#####",
        ".###........####",
        ".##..........###",
        "##............##",
        "##..............",
        "##..............",
        "##..............",
        "##..............",
        "##............#.",
        ".##..........##.",
        ".###........###.",
        "..###......###..",
        "...##########...",
        ".....######.....",
    ];
    let ox = cx - 8;
    let oy = cy - 8;
    for (row, bits) in ROWS.iter().enumerate() {
        for (col, ch) in bits.chars().enumerate() {
            if ch == '#' {
                put(buffer, width, height, ox + col as i32, oy + row as i32, color);
            }
        }
    }
}

fn put(buffer: &mut [u32], width: u32, height: u32, x: i32, y: i32, color: u32) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let i = (y as u32 * width + x as u32) as usize;
    if i < buffer.len() {
        buffer[i] = color;
    }
}

#[cfg(feature = "drawing")]
fn draw_shape_desktop(
    origin: (i32, i32),
    win_w: u32,
    win_h: u32,
    buffer: &mut [u32],
    shape: &Shape,
) {
    let local = shape.offset(-origin.0, -origin.1);
    draw_shape_xrgb(buffer, win_w, win_h, &local);
}

fn create_window(
    event_loop: &ActiveEventLoop,
    rect: &MonitorRect,
    image: &BgraImage,
) -> Result<OverlayWindow, String> {
    let mut attrs = Window::default_attributes()
        .with_title("simple-capture region")
        .with_decorations(false)
        .with_resizable(false)
        .with_transparent(false)
        .with_active(true)
        .with_cursor(CursorIcon::Crosshair)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_position(PhysicalPosition::new(rect.x, rect.y))
        .with_inner_size(PhysicalSize::new(rect.width, rect.height));

    #[cfg(target_os = "windows")]
    {
        use winit::platform::windows::WindowAttributesExtWindows;
        attrs = attrs.with_skip_taskbar(true);
    }

    let window = event_loop
        .create_window(attrs)
        .map_err(|_| "Could not create region overlay".to_owned())?;
    let window = Arc::new(window);

    let context = Context::new(window.clone())
        .map_err(|_| "Could not create overlay draw context".to_owned())?;
    let surface = Surface::new(&context, window.clone())
        .map_err(|_| "Could not create overlay surface".to_owned())?;

    let dimmed = bgra_to_xrgb(image, BRIGHTNESS);

    Ok(OverlayWindow {
        window,
        surface,
        _context: context,
        dimmed,
        source: image.clone(),
        origin: (rect.x, rect.y),
        width: image.width,
        height: image.height,
    })
}
