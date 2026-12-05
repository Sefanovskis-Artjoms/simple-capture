//! Floating tool strip for the region overlay (+ width / colour popups).

use crate::capture::MonitorRect;
use crate::drawing::{
    bitmap_text_width, clamp_stroke_width, draw_bitmap_text, format_fields, parse_fields,
    stroke_demo_h, ColorFormat, UiTool, COLOR_PRESETS, DEFAULT_STROKE_COLOR, DEFAULT_STROKE_WIDTH,
    MAX_STROKE_WIDTH,
};

pub const BUTTON: i32 = 32;
pub const GAP: i32 = 8;
pub const PAD: i32 = 6;
pub const DRAW_TOOL_COUNT: i32 = 6;
/// Draw tools + width + fill + colour.
pub const STRIP_SLOTS: i32 = DRAW_TOOL_COUNT + 3;
pub const STRIP_W: i32 = PAD * 2 + BUTTON * STRIP_SLOTS + GAP * (STRIP_SLOTS - 1);
pub const STRIP_H: i32 = PAD * 2 + BUTTON;

pub const WIDTH_PRESETS: [i32; 4] = [1, 3, 5, 8];

const POPUP_PAD: i32 = 8;
const POPUP_ROW_H: i32 = 22;
const POPUP_GAP: i32 = 4;
const DEMO_COL_W: i32 = 130;
const LABEL_COL_W: i32 = 28; // fits "8px"
/// Wider editable custom-width field.
const FIELD_COL_W: i32 = 52;
const POPUP_INNER_W: i32 = FIELD_COL_W + 8 + DEMO_COL_W;
pub const POPUP_W: i32 = POPUP_PAD * 2 + POPUP_INNER_W;
/// 4 presets + separator + custom row.
pub const POPUP_H: i32 = POPUP_PAD * 2 + POPUP_ROW_H * 4 + POPUP_GAP + 1 + POPUP_GAP + POPUP_ROW_H;

const COLOUR_SWATCH: i32 = 22;
const COLOUR_SWATCH_GAP: i32 = 6;
const COLOUR_SWATCH_ROW_W: i32 =
    COLOUR_SWATCH * 6 + COLOUR_SWATCH_GAP * 5;
const COLOUR_HEX_FIELD_W: i32 = 90;
const COLOUR_CHAN_FIELD_W: i32 = 36;
const COLOUR_FORMAT_BTN_W: i32 = 40;
const COLOUR_POPUP_INNER_W: i32 = COLOUR_SWATCH_ROW_W;
pub const COLOUR_POPUP_W: i32 = POPUP_PAD * 2 + COLOUR_POPUP_INNER_W;
pub const COLOUR_POPUP_H: i32 =
    POPUP_PAD * 2 + POPUP_ROW_H + POPUP_GAP + 1 + POPUP_GAP + COLOUR_SWATCH;

const INK: u32 = 0x00E8_E8F0;
const ACCENT: u32 = 0x00E0_2020;
const PANEL: u32 = 0x0028_2830;
const FIELD_BG: u32 = 0x0018_181E;
/// Focused custom field — clearly lighter than the idle field.
const FIELD_FOCUS: u32 = 0x00D0_D0D8;
const FIELD_FOCUS_INK: u32 = 0x0020_2028;
const ROW_HOVER: u32 = 0x0038_3840;
const SEP: u32 = 0x0050_5058;
const SWATCH_BORDER: u32 = 0x0010_1018;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteHit {
    Tool(UiTool),
    WidthButton,
    /// Preset row in the width popup.
    WidthPreset(i32),
    /// Custom width text field.
    WidthCustomField,
    /// Anywhere else on the width popup panel (keeps it open).
    WidthPopup,
    /// Toggle fill on/off for new rect/ellipse shapes.
    FillButton,
    ColourButton,
    ColourPreset(u32),
    /// Colour input field index (0 = hex / R / H, 1 = G / S, 2 = B / L).
    ColourField(usize),
    ColourFormatToggle,
    ColourPopup,
    Grip,
}

#[derive(Debug, Clone)]
pub struct ToolPalette {
    /// Top-left of the strip in desktop coords.
    pub origin: (i32, i32),
    /// True after the user has dragged the strip this session.
    pub user_placed: bool,
    dragging: bool,
    drag_grab: (i32, i32),
    pub width_popup_open: bool,
    pub colour_popup_open: bool,
    /// Popups open below the strip when true.
    popup_below: bool,
    pub custom_width_text: String,
    pub custom_field_focused: bool,
    pub colour_format: ColorFormat,
    pub colour_fields: [String; 3],
    /// `Some(i)` when colour field `i` is focused.
    pub colour_field_focused: Option<usize>,
}

impl Default for ToolPalette {
    fn default() -> Self {
        Self {
            origin: (0, 0),
            user_placed: false,
            dragging: false,
            drag_grab: (0, 0),
            width_popup_open: false,
            colour_popup_open: false,
            popup_below: true,
            custom_width_text: DEFAULT_STROKE_WIDTH.to_string(),
            custom_field_focused: false,
            colour_format: ColorFormat::Hex,
            colour_fields: format_fields(ColorFormat::Hex, DEFAULT_STROKE_COLOR),
            colour_field_focused: None,
        }
    }
}

const TOOLS: [UiTool; 6] = [
    UiTool::Pointer,
    UiTool::Freehand,
    UiTool::Rectangle,
    UiTool::Line,
    UiTool::Arrow,
    UiTool::Circle,
];

impl ToolPalette {
    pub fn layout_for(&mut self, selection: MonitorRect, desktop: MonitorRect) {
        if self.user_placed {
            self.clamp_to_desktop(desktop);
            self.place_popup(desktop);
            return;
        }
        let cx = selection.x + selection.width as i32 / 2 - STRIP_W / 2;
        let below_y = selection.y + selection.height as i32 + 10;
        let origin = if below_y + STRIP_H <= desktop.y + desktop.height as i32 {
            (cx, below_y)
        } else {
            let y = selection.y + selection.height as i32 - STRIP_H - 8;
            (cx, y.max(selection.y + 4))
        };
        self.origin = origin;
        self.clamp_to_desktop(desktop);
        self.place_popup(desktop);
    }

    fn clamp_to_desktop(&mut self, desktop: MonitorRect) {
        let max_x = desktop.x + desktop.width as i32 - STRIP_W;
        let max_y = desktop.y + desktop.height as i32 - STRIP_H;
        self.origin.0 = self.origin.0.clamp(desktop.x, max_x.max(desktop.x));
        self.origin.1 = self.origin.1.clamp(desktop.y, max_y.max(desktop.y));
    }

    fn place_popup(&mut self, desktop: MonitorRect) {
        let tallest = POPUP_H.max(COLOUR_POPUP_H);
        let below_y = self.origin.1 + STRIP_H + 4;
        let above_y = self.origin.1 - tallest - 4;
        self.popup_below = below_y + tallest <= desktop.y + desktop.height as i32
            || above_y < desktop.y;
    }

    pub fn bounds(&self) -> MonitorRect {
        MonitorRect {
            x: self.origin.0,
            y: self.origin.1,
            width: STRIP_W as u32,
            height: STRIP_H as u32,
        }
    }

    fn slot_center(&self, index: i32) -> (i32, i32) {
        (
            self.origin.0 + PAD + index * (BUTTON + GAP) + BUTTON / 2,
            self.origin.1 + PAD + BUTTON / 2,
        )
    }

    fn tool_center(&self, index: usize) -> (i32, i32) {
        self.slot_center(index as i32)
    }

    fn width_button_center(&self) -> (i32, i32) {
        self.slot_center(DRAW_TOOL_COUNT)
    }

    fn fill_button_center(&self) -> (i32, i32) {
        self.slot_center(DRAW_TOOL_COUNT + 1)
    }

    fn colour_button_center(&self) -> (i32, i32) {
        self.slot_center(DRAW_TOOL_COUNT + 2)
    }

    pub fn popup_origin(&self) -> (i32, i32) {
        let (bx, _) = self.width_button_center();
        let x = bx - POPUP_W / 2;
        let y = if self.popup_below {
            self.origin.1 + STRIP_H + 4
        } else {
            self.origin.1 - POPUP_H - 4
        };
        (x, y)
    }

    pub fn popup_bounds(&self) -> MonitorRect {
        let (x, y) = self.popup_origin();
        MonitorRect {
            x,
            y,
            width: POPUP_W as u32,
            height: POPUP_H as u32,
        }
    }

    pub fn colour_popup_origin(&self) -> (i32, i32) {
        let (bx, _) = self.colour_button_center();
        let x = bx - COLOUR_POPUP_W / 2;
        let y = if self.popup_below {
            self.origin.1 + STRIP_H + 4
        } else {
            self.origin.1 - COLOUR_POPUP_H - 4
        };
        (x, y)
    }

    pub fn colour_popup_bounds(&self) -> MonitorRect {
        let (x, y) = self.colour_popup_origin();
        MonitorRect {
            x,
            y,
            width: COLOUR_POPUP_W as u32,
            height: COLOUR_POPUP_H as u32,
        }
    }

    fn colour_format_btn_rect(&self) -> MonitorRect {
        let (px, py) = self.colour_popup_origin();
        MonitorRect {
            x: px + POPUP_PAD + COLOUR_POPUP_INNER_W - COLOUR_FORMAT_BTN_W,
            y: py + POPUP_PAD,
            width: COLOUR_FORMAT_BTN_W as u32,
            height: POPUP_ROW_H as u32,
        }
    }

    fn colour_field_rect(&self, index: usize) -> Option<MonitorRect> {
        let count = self.colour_format.field_count();
        if index >= count {
            return None;
        }
        let (px, py) = self.colour_popup_origin();
        let y = py + POPUP_PAD;
        let avail = COLOUR_POPUP_INNER_W - COLOUR_FORMAT_BTN_W - 6;
        match self.colour_format {
            ColorFormat::Hex => Some(MonitorRect {
                x: px + POPUP_PAD,
                y,
                width: COLOUR_HEX_FIELD_W.min(avail) as u32,
                height: POPUP_ROW_H as u32,
            }),
            ColorFormat::Rgb | ColorFormat::Hsl => {
                let gap = 4;
                let fw = ((avail - gap * 2) / 3).min(COLOUR_CHAN_FIELD_W);
                let x = px + POPUP_PAD + index as i32 * (fw + gap);
                Some(MonitorRect {
                    x,
                    y,
                    width: fw as u32,
                    height: POPUP_ROW_H as u32,
                })
            }
        }
    }

    fn colour_swatch_rect(&self, index: usize) -> MonitorRect {
        let (px, py) = self.colour_popup_origin();
        let y = py + POPUP_PAD + POPUP_ROW_H + POPUP_GAP + 1 + POPUP_GAP;
        let x = px + POPUP_PAD + index as i32 * (COLOUR_SWATCH + COLOUR_SWATCH_GAP);
        MonitorRect {
            x,
            y,
            width: COLOUR_SWATCH as u32,
            height: COLOUR_SWATCH as u32,
        }
    }

    fn preset_row_rect(&self, index: usize) -> MonitorRect {
        let (px, py) = self.popup_origin();
        MonitorRect {
            x: px + POPUP_PAD,
            y: py + POPUP_PAD + index as i32 * POPUP_ROW_H,
            width: POPUP_INNER_W as u32,
            height: POPUP_ROW_H as u32,
        }
    }

    fn custom_row_y(&self) -> i32 {
        let (_, py) = self.popup_origin();
        py + POPUP_PAD + POPUP_ROW_H * 4 + POPUP_GAP + 1 + POPUP_GAP
    }

    fn custom_field_rect(&self) -> MonitorRect {
        let (px, _) = self.popup_origin();
        MonitorRect {
            x: px + POPUP_PAD,
            y: self.custom_row_y(),
            width: FIELD_COL_W as u32,
            height: POPUP_ROW_H as u32,
        }
    }

    pub fn open_width_popup(&mut self, current_width: i32, desktop: MonitorRect) {
        self.close_colour_popup();
        self.width_popup_open = true;
        self.custom_width_text = clamp_stroke_width(current_width).to_string();
        self.custom_field_focused = false;
        self.place_popup(desktop);
    }

    pub fn close_width_popup(&mut self) {
        self.width_popup_open = false;
        self.custom_field_focused = false;
    }

    pub fn toggle_width_popup(&mut self, current_width: i32, desktop: MonitorRect) {
        if self.width_popup_open {
            self.close_width_popup();
        } else {
            self.open_width_popup(current_width, desktop);
        }
    }

    pub fn open_colour_popup(&mut self, current_color: u32, desktop: MonitorRect) {
        self.close_width_popup();
        self.colour_popup_open = true;
        self.colour_fields = format_fields(self.colour_format, current_color);
        self.colour_field_focused = None;
        self.place_popup(desktop);
    }

    pub fn close_colour_popup(&mut self) {
        self.colour_popup_open = false;
        self.colour_field_focused = None;
    }

    pub fn toggle_colour_popup(&mut self, current_color: u32, desktop: MonitorRect) {
        if self.colour_popup_open {
            self.close_colour_popup();
        } else {
            self.open_colour_popup(current_color, desktop);
        }
    }

    pub fn sync_colour_fields(&mut self, color: u32) {
        self.colour_fields = format_fields(self.colour_format, color);
    }

    /// Cycle Hex → RGB → HSL, rewriting fields from `color`.
    pub fn cycle_colour_format(&mut self, color: u32) {
        self.colour_format = self.colour_format.next();
        self.colour_fields = format_fields(self.colour_format, color);
        self.colour_field_focused = None;
    }

    pub fn apply_colour_fields(&self) -> Option<u32> {
        parse_fields(self.colour_format, &self.colour_fields)
    }

    pub fn type_colour_char(&mut self, ch: char) -> Option<u32> {
        let Some(idx) = self.colour_field_focused else {
            return None;
        };
        let ch = match self.colour_format {
            ColorFormat::Hex => {
                if ch == '#' {
                    '#'
                } else if ch.is_ascii_hexdigit() {
                    ch.to_ascii_uppercase()
                } else {
                    return None;
                }
            }
            ColorFormat::Rgb | ColorFormat::Hsl => {
                if ch.is_ascii_digit() {
                    ch
                } else {
                    return None;
                }
            }
        };
        let max_len = match self.colour_format {
            ColorFormat::Hex => 7, // #RRGGBB
            ColorFormat::Rgb => 3,
            ColorFormat::Hsl => {
                if idx == 0 {
                    3
                } else {
                    3
                }
            }
        };
        if self.colour_fields[idx].len() >= max_len {
            return None;
        }
        // Hex: auto-insert '#' if typing a digit into empty field.
        if matches!(self.colour_format, ColorFormat::Hex)
            && self.colour_fields[idx].is_empty()
            && ch != '#'
        {
            self.colour_fields[idx].push('#');
        }
        self.colour_fields[idx].push(ch);
        self.apply_colour_fields()
    }

    pub fn backspace_colour_field(&mut self) -> Option<u32> {
        let Some(idx) = self.colour_field_focused else {
            return None;
        };
        self.colour_fields[idx].pop();
        self.apply_colour_fields()
    }

    /// Apply typed custom width if valid; returns Some(new_width) when applied.
    pub fn apply_custom_text(&mut self) -> Option<i32> {
        let trimmed = self.custom_width_text.trim();
        if trimmed.is_empty() {
            return None;
        }
        let Ok(v) = trimmed.parse::<i32>() else {
            return None;
        };
        if !(1..=MAX_STROKE_WIDTH).contains(&v) {
            return None;
        }
        let w = clamp_stroke_width(v);
        self.custom_width_text = w.to_string();
        Some(w)
    }

    pub fn type_custom_digit(&mut self, ch: char) -> Option<i32> {
        if !ch.is_ascii_digit() {
            return None;
        }
        let mut next = self.custom_width_text.clone();
        if next.len() >= 2 {
            next.clear();
        }
        next.push(ch);
        if let Ok(v) = next.parse::<i32>() {
            if v > MAX_STROKE_WIDTH {
                return None;
            }
        }
        self.custom_width_text = next;
        self.apply_custom_text()
    }

    pub fn backspace_custom(&mut self) -> Option<i32> {
        self.custom_width_text.pop();
        self.apply_custom_text()
    }

    pub fn hit_test(&self, at: (i32, i32)) -> Option<PaletteHit> {
        if self.width_popup_open {
            if let Some(hit) = self.hit_width_popup(at) {
                return Some(hit);
            }
        }
        if self.colour_popup_open {
            if let Some(hit) = self.hit_colour_popup(at) {
                return Some(hit);
            }
        }

        let r = BUTTON / 2;
        for (i, tool) in TOOLS.iter().enumerate() {
            let (cx, cy) = self.tool_center(i);
            if (at.0 - cx).pow(2) + (at.1 - cy).pow(2) <= r * r {
                return Some(PaletteHit::Tool(*tool));
            }
        }
        let (wx, wy) = self.width_button_center();
        if (at.0 - wx).pow(2) + (at.1 - wy).pow(2) <= r * r {
            return Some(PaletteHit::WidthButton);
        }
        let (fx, fy) = self.fill_button_center();
        if (at.0 - fx).pow(2) + (at.1 - fy).pow(2) <= r * r {
            return Some(PaletteHit::FillButton);
        }
        let (cx, cy) = self.colour_button_center();
        if (at.0 - cx).pow(2) + (at.1 - cy).pow(2) <= r * r {
            return Some(PaletteHit::ColourButton);
        }
        if self.bounds().contains_point(at.0, at.1) {
            return Some(PaletteHit::Grip);
        }
        None
    }

    fn hit_width_popup(&self, at: (i32, i32)) -> Option<PaletteHit> {
        let b = self.popup_bounds();
        if !b.contains_point(at.0, at.1) {
            return None;
        }
        for (i, &preset) in WIDTH_PRESETS.iter().enumerate() {
            let row = self.preset_row_rect(i);
            if row.contains_point(at.0, at.1) {
                return Some(PaletteHit::WidthPreset(preset));
            }
        }
        if self.custom_field_rect().contains_point(at.0, at.1) {
            return Some(PaletteHit::WidthCustomField);
        }
        Some(PaletteHit::WidthPopup)
    }

    fn hit_colour_popup(&self, at: (i32, i32)) -> Option<PaletteHit> {
        let b = self.colour_popup_bounds();
        if !b.contains_point(at.0, at.1) {
            return None;
        }
        if self.colour_format_btn_rect().contains_point(at.0, at.1) {
            return Some(PaletteHit::ColourFormatToggle);
        }
        for i in 0..self.colour_format.field_count() {
            if self
                .colour_field_rect(i)
                .is_some_and(|r| r.contains_point(at.0, at.1))
            {
                return Some(PaletteHit::ColourField(i));
            }
        }
        for (i, &preset) in COLOR_PRESETS.iter().enumerate() {
            if self.colour_swatch_rect(i).contains_point(at.0, at.1) {
                return Some(PaletteHit::ColourPreset(preset));
            }
        }
        Some(PaletteHit::ColourPopup)
    }

    pub fn begin_drag(&mut self, at: (i32, i32)) {
        self.dragging = true;
        self.drag_grab = (at.0 - self.origin.0, at.1 - self.origin.1);
        self.user_placed = true;
        self.close_width_popup();
        self.close_colour_popup();
    }

    pub fn drag_to(&mut self, at: (i32, i32), desktop: MonitorRect) {
        if !self.dragging {
            return;
        }
        self.origin = (at.0 - self.drag_grab.0, at.1 - self.drag_grab.1);
        self.clamp_to_desktop(desktop);
    }

    pub fn end_drag(&mut self) {
        self.dragging = false;
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }
}

/// Paint the strip (+ optional width / colour popups) into a monitor softbuffer.
pub fn paint_palette(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    monitor_origin: (i32, i32),
    palette: &ToolPalette,
    active: UiTool,
    stroke_width: i32,
    stroke_color: u32,
    fill_enabled: bool,
) {
    let ox = monitor_origin.0;
    let oy = monitor_origin.1;

    let b = palette.bounds();
    fill_round_rect(
        buffer,
        width,
        height,
        b.x - ox,
        b.y - oy,
        STRIP_W,
        STRIP_H,
        8,
        PANEL,
    );

    for (i, tool) in TOOLS.iter().enumerate() {
        let (cx, cy) = palette.tool_center(i);
        paint_tool_button(
            buffer,
            width,
            height,
            cx - ox,
            cy - oy,
            active == *tool,
            *tool,
            stroke_color,
        );
    }

    let (wx, wy) = palette.width_button_center();
    paint_width_button(
        buffer,
        width,
        height,
        wx - ox,
        wy - oy,
        palette.width_popup_open,
        stroke_width,
    );

    let (fx, fy) = palette.fill_button_center();
    paint_fill_button(
        buffer,
        width,
        height,
        fx - ox,
        fy - oy,
        fill_enabled,
        stroke_color,
    );

    let (cx, cy) = palette.colour_button_center();
    paint_colour_button(
        buffer,
        width,
        height,
        cx - ox,
        cy - oy,
        palette.colour_popup_open,
        stroke_color,
    );

    if palette.width_popup_open {
        paint_width_popup(buffer, width, height, ox, oy, palette, stroke_width);
    }
    if palette.colour_popup_open {
        paint_colour_popup(buffer, width, height, ox, oy, palette, stroke_color);
    }
}

fn paint_fill_button(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    cx: i32,
    cy: i32,
    fill_enabled: bool,
    stroke_color: u32,
) {
    let r = BUTTON / 2;
    let fill = if fill_enabled { 0x005A_5A66 } else { 0x00C8_C8D0 };
    fill_circle(buffer, width, height, cx, cy, r, fill);
    if fill_enabled {
        for dy in -(r - 1)..0 {
            for dx in -(r - 1)..0 {
                if dx * dx + dy * dy > (r - 2) * (r - 2) {
                    continue;
                }
                if dx * dx + dy * dy > (r - 5) * (r - 5) {
                    put(buffer, width, height, cx + dx, cy + dy, 0x0030_3038);
                }
            }
        }
    }
    // Paint-bucket silhouette (from reference PNG), pouring bottom-left.
    let ink = if fill_enabled { INK } else { 0x0020_2028 };
    let paint = stroke_color & 0x00FF_FFFF;
    // `#` = outline/handle; `p` = paint (only drawn when fill is on).
    const BUCKET: [&str; 16] = [
        "........#####...",
        "........##.##...",
        "........##..#...",
        ".......####.#...",
        "......#######...",
        ".....########...",
        "....###p##p###..",
        "...###pp##pp###.",
        "..###pppppppp###",
        ".####ppppppppp##",
        ".#####pppppppp##",
        "#######pppppp###",
        "ppp..###pppp###.",
        "ppp...###pp###..",
        "ppp....######...",
        "ppp.....####....",
    ];
    let ox = cx - 8;
    let oy = cy - 8;
    for (row, bits) in BUCKET.iter().enumerate() {
        for (col, ch) in bits.chars().enumerate() {
            let color = match ch {
                '#' => ink,
                'p' | 'P' if fill_enabled => paint,
                _ => continue,
            };
            put(buffer, width, height, ox + col as i32, oy + row as i32, color);
        }
    }
}

fn paint_colour_button(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    cx: i32,
    cy: i32,
    active: bool,
    stroke_color: u32,
) {
    let r = BUTTON / 2;
    let fill = if active { 0x005A_5A66 } else { 0x00C8_C8D0 };
    fill_circle(buffer, width, height, cx, cy, r, fill);
    if active {
        for dy in -(r - 1)..0 {
            for dx in -(r - 1)..0 {
                if dx * dx + dy * dy > (r - 2) * (r - 2) {
                    continue;
                }
                if dx * dx + dy * dy > (r - 5) * (r - 5) {
                    put(buffer, width, height, cx + dx, cy + dy, 0x0030_3038);
                }
            }
        }
    }
    // Filled colour square with dark border.
    let half: i32 = 7;
    let color = stroke_color & 0x00FF_FFFF;
    for dy in -half..=half {
        for dx in -half..=half {
            let edge = dx.abs() == half || dy.abs() == half;
            put(
                buffer,
                width,
                height,
                cx + dx,
                cy + dy,
                if edge { SWATCH_BORDER } else { color },
            );
        }
    }
}

fn paint_colour_popup(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    ox: i32,
    oy: i32,
    palette: &ToolPalette,
    stroke_color: u32,
) {
    let (px, py) = palette.colour_popup_origin();
    fill_round_rect(
        buffer,
        width,
        height,
        px - ox,
        py - oy,
        COLOUR_POPUP_W,
        COLOUR_POPUP_H,
        8,
        PANEL,
    );

    // Input fields
    for i in 0..palette.colour_format.field_count() {
        let Some(field) = palette.colour_field_rect(i) else {
            continue;
        };
        let focused = palette.colour_field_focused == Some(i);
        let field_fill = if focused { FIELD_FOCUS } else { FIELD_BG };
        let field_ink = if focused { FIELD_FOCUS_INK } else { INK };
        fill_round_rect(
            buffer,
            width,
            height,
            field.x - ox,
            field.y - oy + 2,
            field.width as i32,
            POPUP_ROW_H - 4,
            2,
            field_fill,
        );
        let text = &palette.colour_fields[i];
        let tw = bitmap_text_width(text);
        let tx = field.x + 4;
        let ty = field.y + (POPUP_ROW_H - 7) / 2;
        draw_bitmap_text(buffer, width, height, tx - ox, ty - oy, text, field_ink);
        if focused {
            let cx = tx + tw + 1;
            for dy in 0..9 {
                put(buffer, width, height, cx - ox, ty - oy + dy - 1, field_ink);
            }
        }
        let _ = tw;
    }

    // Format toggle
    let btn = palette.colour_format_btn_rect();
    fill_round_rect(
        buffer,
        width,
        height,
        btn.x - ox,
        btn.y - oy + 2,
        COLOUR_FORMAT_BTN_W,
        POPUP_ROW_H - 4,
        2,
        ROW_HOVER,
    );
    let label = palette.colour_format.label();
    let lw = bitmap_text_width(label);
    let lx = btn.x + (COLOUR_FORMAT_BTN_W - lw).max(0) / 2;
    let ly = btn.y + (POPUP_ROW_H - 7) / 2;
    draw_bitmap_text(buffer, width, height, lx - ox, ly - oy, label, INK);

    // Separator
    let sep_y = py + POPUP_PAD + POPUP_ROW_H + POPUP_GAP;
    for x in (px + POPUP_PAD)..(px + POPUP_PAD + COLOUR_POPUP_INNER_W) {
        put(buffer, width, height, x - ox, sep_y - oy, SEP);
    }

    // Swatches
    for (i, &preset) in COLOR_PRESETS.iter().enumerate() {
        let r = palette.colour_swatch_rect(i);
        let selected = stroke_color == preset;
        for dy in 0..COLOUR_SWATCH {
            for dx in 0..COLOUR_SWATCH {
                let edge = dx == 0
                    || dy == 0
                    || dx == COLOUR_SWATCH - 1
                    || dy == COLOUR_SWATCH - 1;
                let color = if edge {
                    if selected {
                        INK
                    } else {
                        SWATCH_BORDER
                    }
                } else {
                    preset
                };
                put(buffer, width, height, r.x + dx - ox, r.y + dy - oy, color);
            }
        }
    }
}

fn paint_width_button(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    cx: i32,
    cy: i32,
    active: bool,
    _stroke_width: i32,
) {
    let r = BUTTON / 2;
    let fill = if active { 0x005A_5A66 } else { 0x00C8_C8D0 };
    fill_circle(buffer, width, height, cx, cy, r, fill);
    if active {
        for dy in -(r - 1)..0 {
            for dx in -(r - 1)..0 {
                if dx * dx + dy * dy > (r - 2) * (r - 2) {
                    continue;
                }
                if dx * dx + dy * dy > (r - 5) * (r - 5) {
                    put(buffer, width, height, cx + dx, cy + dy, 0x0030_3038);
                }
            }
        }
    }
    let ink = if active { INK } else { 0x0020_2028 };
    // Three stacked lines, each a bit thicker.
    let lines = [(cy - 6, 1), (cy, 2), (cy + 6, 3)];
    for (y, th) in lines {
        let half = th / 2;
        for x in (cx - 8)..=(cx + 8) {
            for dy in -half..=half {
                put(buffer, width, height, x, y + dy, ink);
            }
            if th % 2 == 0 {
                // even thickness: ensure visible band
                put(buffer, width, height, x, y + half, ink);
            }
        }
    }
}

fn paint_width_popup(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    ox: i32,
    oy: i32,
    palette: &ToolPalette,
    stroke_width: i32,
) {
    let (px, py) = palette.popup_origin();
    fill_round_rect(
        buffer,
        width,
        height,
        px - ox,
        py - oy,
        POPUP_W,
        POPUP_H,
        8,
        PANEL,
    );

    for (i, &preset) in WIDTH_PRESETS.iter().enumerate() {
        let row = palette.preset_row_rect(i);
        let selected = stroke_width == preset;
        if selected {
            fill_round_rect(
                buffer,
                width,
                height,
                row.x - ox,
                row.y - oy,
                POPUP_INNER_W,
                POPUP_ROW_H - 2,
                2,
                ROW_HOVER,
            );
        }
        let label = format!("{preset}px");
        let label_w = bitmap_text_width(&label);
        let text_x = row.x + (LABEL_COL_W - label_w).max(0) / 2;
        let text_y = row.y + (POPUP_ROW_H - 7) / 2;
        draw_bitmap_text(
            buffer,
            width,
            height,
            text_x - ox,
            text_y - oy,
            &label,
            INK,
        );
        let demo_x = row.x + FIELD_COL_W + 8;
        let demo_y = row.y + POPUP_ROW_H / 2;
        let demo_sw = preset.min(DEMO_COL_W);
        stroke_demo_h(
            buffer,
            width,
            height,
            demo_x - ox,
            demo_y - oy,
            DEMO_COL_W,
            demo_sw,
            ACCENT,
        );
    }

    // Separator
    let sep_y = py + POPUP_PAD + POPUP_ROW_H * 4 + POPUP_GAP;
    for x in (px + POPUP_PAD)..(px + POPUP_PAD + POPUP_INNER_W) {
        put(buffer, width, height, x - ox, sep_y - oy, SEP);
    }

    // Custom field + live demo (field only editable after an explicit click)
    let field = palette.custom_field_rect();
    let focused = palette.custom_field_focused;
    let field_fill = if focused { FIELD_FOCUS } else { FIELD_BG };
    let field_ink = if focused { FIELD_FOCUS_INK } else { INK };
    fill_round_rect(
        buffer,
        width,
        height,
        field.x - ox,
        field.y - oy + 2,
        FIELD_COL_W,
        POPUP_ROW_H - 4,
        2,
        field_fill,
    );
    let text = &palette.custom_width_text;
    let tw = bitmap_text_width(text);
    let tx = field.x + (FIELD_COL_W - tw).max(4) / 2;
    let ty = field.y + (POPUP_ROW_H - 7) / 2;
    draw_bitmap_text(buffer, width, height, tx - ox, ty - oy, text, field_ink);
    if focused {
        let cx = tx + tw + 1;
        for dy in 0..9 {
            put(buffer, width, height, cx - ox, ty - oy + dy - 1, field_ink);
        }
    }

    let demo_x = field.x + FIELD_COL_W + 8;
    let demo_y = field.y + POPUP_ROW_H / 2;
    let preview = palette
        .custom_width_text
        .trim()
        .parse::<i32>()
        .ok()
        .filter(|v| (1..=MAX_STROKE_WIDTH).contains(v))
        .unwrap_or(stroke_width);
    let demo_sw = preview.min(DEMO_COL_W);
    stroke_demo_h(
        buffer,
        width,
        height,
        demo_x - ox,
        demo_y - oy,
        DEMO_COL_W,
        demo_sw,
        ACCENT,
    );
}

fn paint_tool_button(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    cx: i32,
    cy: i32,
    active: bool,
    tool: UiTool,
    stroke_color: u32,
) {
    let r = BUTTON / 2;
    let fill = if active { 0x005A_5A66 } else { 0x00C8_C8D0 };
    fill_circle(buffer, width, height, cx, cy, r, fill);

    if active {
        for dy in -(r - 1)..0 {
            for dx in -(r - 1)..0 {
                if dx * dx + dy * dy > (r - 2) * (r - 2) {
                    continue;
                }
                if dx * dx + dy * dy > (r - 5) * (r - 5) {
                    put(buffer, width, height, cx + dx, cy + dy, 0x0030_3038);
                }
            }
        }
    }

    let ink = if active { INK } else { 0x0020_2028 };
    // Shape glyphs follow the active pen colour (light ink when the button is pressed).
    let accent = if active {
        INK
    } else {
        stroke_color & 0x00FF_FFFF
    };

    match tool {
        UiTool::Pointer => {
            // Classic arrow cursor (11×16).
            const ROWS: [&str; 16] = [
                "#..........",
                "##.........",
                "#.#........",
                "#..#.......",
                "#...#......",
                "#....#.....",
                "#.....#....",
                "#......#...",
                "#.......#..",
                "#........#.",
                "#....######",
                "#...#......",
                "#..#.......",
                "#.#........",
                "##.........",
                "#..........",
            ];
            blit_icon(buffer, width, height, cx - 5, cy - 8, &ROWS, ink);
        }
        UiTool::Rectangle => {
            const ROWS: [&str; 12] = [
                "##############",
                "#............#",
                "#............#",
                "#............#",
                "#............#",
                "#............#",
                "#............#",
                "#............#",
                "#............#",
                "#............#",
                "#............#",
                "##############",
            ];
            blit_icon(buffer, width, height, cx - 7, cy - 6, &ROWS, accent);
        }
        UiTool::Line => {
            // Clean 2px diagonal.
            const ROWS: [&str; 14] = [
                "............##",
                "...........##.",
                "..........##..",
                ".........##...",
                "........##....",
                ".......##.....",
                "......##......",
                ".....##.......",
                "....##........",
                "...##.........",
                "..##..........",
                ".##...........",
                "##............",
                "#.............",
            ];
            blit_icon(buffer, width, height, cx - 7, cy - 7, &ROWS, accent);
        }
        UiTool::Arrow => {
            // Vertical arrow: 7-wide head, tall 1px shaft.
            const ROWS: [&str; 16] = [
                "...#...",
                "..###..",
                ".#####.",
                "#######",
                "...#...",
                "...#...",
                "...#...",
                "...#...",
                "...#...",
                "...#...",
                "...#...",
                "...#...",
                "...#...",
                "...#...",
                "...#...",
                "...#...",
            ];
            blit_icon(buffer, width, height, cx - 3, cy - 8, &ROWS, accent);
        }
        UiTool::Circle => {
            // Even ring (16×16).
            const ROWS: [&str; 16] = [
                "......####......",
                "....##....##....",
                "...#........#...",
                "..#..........#..",
                ".#............#.",
                ".#............#.",
                "#..............#",
                "#..............#",
                "#..............#",
                "#..............#",
                ".#............#.",
                ".#............#.",
                "..#..........#..",
                "...#........#...",
                "....##....##....",
                "......####......",
            ];
            blit_icon(buffer, width, height, cx - 8, cy - 8, &ROWS, accent);
        }
        UiTool::Freehand => {
            // Pen tip traced from asset (diagonal, tip bottom-left).
            const ROWS: [&str; 16] = [
                "............###.",
                "...........#####",
                "..........######",
                ".........#.#####",
                "........###.###.",
                ".......#####.#..",
                "......#######...",
                ".....#######....",
                "....#######.....",
                "...#######......",
                "..#######.......",
                ".#######........",
                ".######.........",
                "######..........",
                "#####...........",
                "###.............",
            ];
            blit_icon(buffer, width, height, cx - 8, cy - 8, &ROWS, accent);
        }
    }
}

fn blit_icon(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    ox: i32,
    oy: i32,
    rows: &[&str],
    color: u32,
) {
    for (row, bits) in rows.iter().enumerate() {
        for (col, ch) in bits.chars().enumerate() {
            if ch == '#' {
                put(buffer, width, height, ox + col as i32, oy + row as i32, color);
            }
        }
    }
}

fn fill_circle(buffer: &mut [u32], width: u32, height: u32, cx: i32, cy: i32, r: i32, color: u32) {
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                put(buffer, width, height, cx + dx, cy + dy, color);
            }
        }
    }
}

fn fill_round_rect(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rad: i32,
    color: u32,
) {
    let rad = rad.min(w / 2).min(h / 2).max(0);
    for py in y..y + h {
        for px in x..x + w {
            if rad > 0 {
                let in_corner =
                    |cx: i32, cy: i32| (px - cx).pow(2) + (py - cy).pow(2) > rad * rad;
                let left = px < x + rad;
                let right = px >= x + w - rad;
                let top = py < y + rad;
                let bottom = py >= y + h - rad;
                if left && top && in_corner(x + rad, y + rad) {
                    continue;
                }
                if right && top && in_corner(x + w - 1 - rad, y + rad) {
                    continue;
                }
                if left && bottom && in_corner(x + rad, y + h - 1 - rad) {
                    continue;
                }
                if right && bottom && in_corner(x + w - 1 - rad, y + h - 1 - rad) {
                    continue;
                }
            }
            put(buffer, width, height, px, py, color);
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
