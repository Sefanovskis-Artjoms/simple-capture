//! Region capture session: freeze overlay + Flameshot-style selection/draw/copy.

mod overlay;
#[cfg(feature = "drawing")]
mod palette;
mod selection;

pub use overlay::RegionOverlay;
pub use selection::{Handle, SelectionHit, SelectionPhase, SelectionState};

use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{CursorIcon, WindowId};

use crate::capture::{crop_bgra, BgraImage};

#[cfg(feature = "drawing")]
use crate::drawing::{
    hit_border as shape_hit_border, DrawingState, Point, RectHandle, Shape, ShapeAdjust, UiTool,
};
#[cfg(feature = "drawing")]
use palette::{PaletteHit, ToolPalette};

/// Outcome of a finished (or cancelled) region session.
#[derive(Debug)]
pub enum SessionOutcome {
    Cancelled,
    /// User pressed Ctrl+C after selection (and optional drawing).
    Copied { image: BgraImage },
}

pub struct RegionSession {
    pub parts: Vec<(i32, i32, BgraImage)>,
    pub overlay: RegionOverlay,
    pub selection: SelectionState,
    #[cfg(feature = "drawing")]
    pub drawing: DrawingState,
    #[cfg(feature = "drawing")]
    pub palette: ToolPalette,
    modifiers: ModifiersState,
    last_cursor: PhysicalPosition<f64>,
    last_cursor_window: Option<WindowId>,
}

impl RegionSession {
    pub fn start(
        event_loop: &ActiveEventLoop,
        parts: Vec<(i32, i32, BgraImage)>,
    ) -> Result<Self, String> {
        let overlay = RegionOverlay::show(event_loop, &parts)?;
        Ok(Self {
            parts,
            overlay,
            selection: SelectionState::default(),
            #[cfg(feature = "drawing")]
            drawing: DrawingState::default(),
            #[cfg(feature = "drawing")]
            palette: ToolPalette::default(),
            modifiers: ModifiersState::empty(),
            last_cursor: PhysicalPosition::new(0.0, 0.0),
            last_cursor_window: None,
        })
    }

    pub fn contains(&self, id: WindowId) -> bool {
        self.overlay.contains(id)
    }

    pub fn paint(&mut self, id: WindowId) {
        let sel = self.selection.normalized();
        #[cfg(feature = "drawing")]
        {
            if let Some(s) = sel {
                self.palette
                    .layout_for(s, self.overlay.desktop_bounds());
            }
            let mut shapes: Vec<&Shape> = self.drawing.shapes.iter().collect();
            if let Some(d) = self.drawing.draft.as_ref() {
                shapes.push(d);
            }
            let selected = self
                .drawing
                .selected
                .and_then(|i| self.drawing.shapes.get(i));
            // Hide the tool strip while creating / moving / resizing the snip.
            let hide_palette = matches!(
                self.selection.phase,
                SelectionPhase::Dragging
                    | SelectionPhase::AdjustingResize
                    | SelectionPhase::AdjustingMove
            );
            let palette = if hide_palette {
                None
            } else {
                sel.map(|_| {
                    (
                        &self.palette,
                        self.drawing.ui_tool,
                        self.drawing.stroke_width,
                        self.drawing.stroke_color,
                        self.drawing.fill_enabled,
                    )
                })
            };
            self.overlay
                .paint_id(id, sel, &shapes, selected, palette);
        }
        #[cfg(not(feature = "drawing"))]
        {
            self.overlay.paint_id(id, sel);
        }
    }

    pub fn paint_all(&mut self) {
        for id in self.overlay.window_ids() {
            self.paint(id);
        }
    }

    pub fn on_modifiers(&mut self, mods: ModifiersState) {
        self.modifiers = mods;
        // Snap (or unsnap) the in-progress shape as soon as Ctrl changes —
        // don't wait for the next mouse move.
        self.reapply_draw_constraint();
    }

    /// Ctrl for drawing constraints. Overlay windows often miss `ModifiersChanged`,
    /// so on Windows we also poll the live key state.
    fn ctrl_held(&self) -> bool {
        if self.modifiers.control_key() {
            return true;
        }
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
            // High bit set ⇒ key is currently down.
            return unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000 != 0 };
        }
        #[cfg(not(target_os = "windows"))]
        {
            false
        }
    }

    /// Re-run the active draw/endpoint drag with the last cursor + current Ctrl.
    #[cfg(feature = "drawing")]
    fn reapply_draw_constraint(&mut self) {
        if !matches!(self.selection.phase, SelectionPhase::Selected) {
            return;
        }
        let drawing = !matches!(self.drawing.adjust, ShapeAdjust::None) || self.drawing.draft.is_some();
        if !drawing {
            return;
        }
        let Some(window_id) = self.last_cursor_window else {
            return;
        };
        let Some(origin) = self.overlay.origin_of(window_id) else {
            return;
        };
        let desktop = Point::new(
            origin.0 + self.last_cursor.x.round() as i32,
            origin.1 + self.last_cursor.y.round() as i32,
        );
        let ctrl = self.ctrl_held();
        self.drawing.drag(desktop, ctrl);
        self.paint_all();
    }

    #[cfg(not(feature = "drawing"))]
    fn reapply_draw_constraint(&mut self) {}

    pub fn on_cursor_moved(
        &mut self,
        window_id: WindowId,
        position: PhysicalPosition<f64>,
    ) -> bool {
        self.last_cursor = position;
        self.last_cursor_window = Some(window_id);

        let Some(origin) = self.overlay.origin_of(window_id) else {
            return false;
        };
        let desktop = (
            origin.0 + position.x.round() as i32,
            origin.1 + position.y.round() as i32,
        );

        #[cfg(feature = "drawing")]
        if self.palette.is_dragging() {
            self.palette
                .drag_to(desktop, self.overlay.desktop_bounds());
            self.paint_all();
            return true;
        }

        match self.selection.phase {
            SelectionPhase::Dragging => {
                self.selection.drag_to(desktop);
                self.paint_all();
                true
            }
            SelectionPhase::AdjustingResize => {
                self.selection.resize_to(desktop);
                self.paint_all();
                true
            }
            SelectionPhase::AdjustingMove => {
                self.selection.move_to(desktop);
                self.paint_all();
                true
            }
            SelectionPhase::Selected => {
                #[cfg(feature = "drawing")]
                {
                    if !matches!(self.drawing.adjust, ShapeAdjust::None)
                        || self.drawing.draft.is_some()
                    {
                        let ctrl = self.ctrl_held();
                        self.drawing
                            .drag(Point::new(desktop.0, desktop.1), ctrl);
                        self.paint_all();
                        return true;
                    }
                }
                self.update_hover_cursor(desktop);
                false
            }
            SelectionPhase::Idle => {
                self.overlay.set_cursor(CursorIcon::Crosshair);
                false
            }
        }
    }

    pub fn on_mouse_input(
        &mut self,
        window_id: WindowId,
        button: MouseButton,
        state: ElementState,
    ) -> Option<SessionOutcome> {
        if button != MouseButton::Left {
            return None;
        }
        let position = if self.last_cursor_window == Some(window_id) {
            self.last_cursor
        } else {
            PhysicalPosition::new(0.0, 0.0)
        };
        let Some(origin) = self.overlay.origin_of(window_id) else {
            return None;
        };
        let desktop = (
            origin.0 + position.x.round() as i32,
            origin.1 + position.y.round() as i32,
        );

        match state {
            ElementState::Pressed => self.on_press(desktop),
            ElementState::Released => self.on_release(desktop),
        }
    }

    fn on_press(&mut self, desktop: (i32, i32)) -> Option<SessionOutcome> {
        match self.selection.phase {
            SelectionPhase::Idle => {
                self.selection.begin(desktop);
                self.paint_all();
            }
            SelectionPhase::Selected => {
                #[cfg(feature = "drawing")]
                {
                    if let Some(hit) = self.palette.hit_test(desktop) {
                        match hit {
                            PaletteHit::Tool(tool) => {
                                self.palette.close_width_popup();
                                self.palette.close_colour_popup();
                                self.drawing.set_ui_tool(tool);
                                self.paint_all();
                            }
                            PaletteHit::WidthButton => {
                                self.palette.toggle_width_popup(
                                    self.drawing.stroke_width,
                                    self.overlay.desktop_bounds(),
                                );
                                self.paint_all();
                            }
                            PaletteHit::WidthPreset(w) => {
                                self.palette.custom_field_focused = false;
                                self.drawing.set_stroke_width(w);
                                self.palette.custom_width_text = w.to_string();
                                self.paint_all();
                            }
                            PaletteHit::WidthCustomField => {
                                self.palette.custom_field_focused = true;
                                self.paint_all();
                            }
                            PaletteHit::WidthPopup => {
                                self.palette.custom_field_focused = false;
                                self.paint_all();
                            }
                            PaletteHit::FillButton => {
                                self.palette.close_width_popup();
                                self.palette.close_colour_popup();
                                self.drawing.toggle_fill();
                                self.paint_all();
                            }
                            PaletteHit::ColourButton => {
                                self.palette.toggle_colour_popup(
                                    self.drawing.stroke_color,
                                    self.overlay.desktop_bounds(),
                                );
                                self.paint_all();
                            }
                            PaletteHit::ColourPreset(c) => {
                                self.palette.colour_field_focused = None;
                                self.drawing.set_stroke_color(c);
                                self.palette.sync_colour_fields(c);
                                self.paint_all();
                            }
                            PaletteHit::ColourField(i) => {
                                self.palette.colour_field_focused = Some(i);
                                self.paint_all();
                            }
                            PaletteHit::ColourFormatToggle => {
                                self.palette
                                    .cycle_colour_format(self.drawing.stroke_color);
                                self.paint_all();
                            }
                            PaletteHit::ColourPopup => {
                                self.palette.colour_field_focused = None;
                                self.paint_all();
                            }
                            PaletteHit::Grip => {
                                self.palette.begin_drag(desktop);
                            }
                        }
                        return None;
                    }
                    if self.palette.width_popup_open {
                        self.palette.close_width_popup();
                        self.paint_all();
                        return None;
                    }
                    if self.palette.colour_popup_open {
                        self.palette.close_colour_popup();
                        self.paint_all();
                        return None;
                    }
                }

                match self.selection.hit_test(desktop) {
                    SelectionHit::Handle(handle) => {
                        self.selection.begin_resize(handle, desktop);
                        self.update_hover_cursor(desktop);
                        self.paint_all();
                        return None;
                    }
                    SelectionHit::Border => {
                        self.selection.begin_move(desktop);
                        self.overlay.set_cursor(CursorIcon::Move);
                        self.paint_all();
                        return None;
                    }
                    _ => {}
                }

                #[cfg(feature = "drawing")]
                {
                    // Adjust focused shape (handles / body) before draw or pointer select.
                    if self.try_begin_shape_adjust(desktop) {
                        self.paint_all();
                        return None;
                    }

                    match self.drawing.ui_tool {
                        UiTool::Pointer => {
                            if self.drawing.select_at(desktop) {
                                let _ = self.drawing.begin_move_selected(desktop);
                                self.overlay.set_cursor(CursorIcon::Move);
                            }
                            self.paint_all();
                            return None;
                        }
                        UiTool::Rectangle | UiTool::Line | UiTool::Arrow | UiTool::Circle => {
                            if matches!(
                                self.selection.hit_test(desktop),
                                SelectionHit::Interior | SelectionHit::Outside
                            ) {
                                // Outside the focused shape: click clears focus
                                // (empty draft discarded); drag starts the next shape.
                                let ctrl = self.ctrl_held();
                                self.drawing
                                    .begin_draw(Point::new(desktop.0, desktop.1), ctrl);
                                self.paint_all();
                            }
                            return None;
                        }
                    }
                }

                #[cfg(not(feature = "drawing"))]
                if matches!(self.selection.hit_test(desktop), SelectionHit::Outside) {
                    self.selection.begin(desktop);
                    self.overlay.set_cursor(CursorIcon::Crosshair);
                    self.paint_all();
                }
            }
            SelectionPhase::Dragging
            | SelectionPhase::AdjustingResize
            | SelectionPhase::AdjustingMove => {}
        }
        None
    }

    fn on_release(&mut self, desktop: (i32, i32)) -> Option<SessionOutcome> {
        #[cfg(feature = "drawing")]
        if self.palette.is_dragging() {
            self.palette.end_drag();
            self.paint_all();
            return None;
        }

        match self.selection.phase {
            SelectionPhase::Dragging => {
                self.selection.end_drag();
                let Some(rect) = self.selection.normalized() else {
                    self.selection.reset();
                    self.paint_all();
                    return None;
                };
                if rect.width < 2 || rect.height < 2 {
                    self.selection.reset();
                    self.overlay.set_cursor(CursorIcon::Crosshair);
                    self.paint_all();
                    return None;
                }
                #[cfg(feature = "drawing")]
                {
                    self.palette.user_placed = false;
                }
                self.update_hover_cursor(desktop);
                self.paint_all();
                None
            }
            SelectionPhase::AdjustingResize | SelectionPhase::AdjustingMove => {
                self.selection.end_adjust();
                let Some(rect) = self.selection.normalized() else {
                    self.selection.reset();
                    self.paint_all();
                    return None;
                };
                if rect.width < 2 || rect.height < 2 {
                    self.selection.reset();
                    self.overlay.set_cursor(CursorIcon::Crosshair);
                    self.paint_all();
                    return None;
                }
                self.update_hover_cursor(desktop);
                self.paint_all();
                None
            }
            SelectionPhase::Selected => {
                #[cfg(feature = "drawing")]
                {
                    self.drawing.end_drag();
                    self.update_hover_cursor(desktop);
                    self.paint_all();
                }
                None
            }
            SelectionPhase::Idle => None,
        }
    }

    pub fn on_keyboard(
        &mut self,
        key: &Key,
        state: ElementState,
        text: Option<&str>,
    ) -> Option<SessionOutcome> {
        // Ctrl press/release should snap immediately even if ModifiersChanged is missed.
        if matches!(key, Key::Named(NamedKey::Control)) {
            self.reapply_draw_constraint();
            return None;
        }

        if state != ElementState::Pressed {
            return None;
        }

        if matches!(key, Key::Named(NamedKey::Escape)) {
            #[cfg(feature = "drawing")]
            if self.palette.width_popup_open {
                self.palette.close_width_popup();
                self.paint_all();
                return None;
            }
            #[cfg(feature = "drawing")]
            if self.palette.colour_popup_open {
                self.palette.close_colour_popup();
                self.paint_all();
                return None;
            }
            #[cfg(feature = "drawing")]
            if self.drawing.selected.is_some() || self.drawing.draft.is_some() {
                self.drawing.clear_selection();
                self.paint_all();
                return None;
            }
            return Some(SessionOutcome::Cancelled);
        }

        #[cfg(feature = "drawing")]
        if self.palette.width_popup_open && self.palette.custom_field_focused {
            if matches!(key, Key::Named(NamedKey::Backspace)) {
                if let Some(w) = self.palette.backspace_custom() {
                    self.drawing.set_stroke_width(w);
                }
                self.paint_all();
                return None;
            }
            if matches!(key, Key::Named(NamedKey::Enter)) {
                if let Some(w) = self.palette.apply_custom_text() {
                    self.drawing.set_stroke_width(w);
                }
                self.palette.custom_field_focused = false;
                self.paint_all();
                return None;
            }
            let mut typed = false;
            if let Some(t) = text {
                for ch in t.chars().filter(|c| c.is_ascii_digit()) {
                    typed = true;
                    if let Some(w) = self.palette.type_custom_digit(ch) {
                        self.drawing.set_stroke_width(w);
                    }
                }
            } else if let Key::Character(c) = key {
                for ch in c.chars().filter(|ch| ch.is_ascii_digit()) {
                    typed = true;
                    if let Some(w) = self.palette.type_custom_digit(ch) {
                        self.drawing.set_stroke_width(w);
                    }
                }
            }
            if typed {
                self.paint_all();
                return None;
            }
        }

        #[cfg(feature = "drawing")]
        if self.palette.colour_popup_open && self.palette.colour_field_focused.is_some() {
            if matches!(key, Key::Named(NamedKey::Backspace)) {
                if let Some(c) = self.palette.backspace_colour_field() {
                    self.drawing.set_stroke_color(c);
                }
                self.paint_all();
                return None;
            }
            if matches!(key, Key::Named(NamedKey::Enter)) {
                if let Some(c) = self.palette.apply_colour_fields() {
                    self.drawing.set_stroke_color(c);
                    self.palette.sync_colour_fields(c);
                }
                self.palette.colour_field_focused = None;
                self.paint_all();
                return None;
            }
            let chars: String = text
                .map(|t| t.to_string())
                .or_else(|| match key {
                    Key::Character(c) => Some(c.to_string()),
                    _ => None,
                })
                .unwrap_or_default();
            let mut any = false;
            for ch in chars.chars() {
                let before = self.palette.colour_fields.clone();
                if let Some(c) = self.palette.type_colour_char(ch) {
                    self.drawing.set_stroke_color(c);
                    any = true;
                } else if self.palette.colour_fields != before {
                    any = true;
                }
            }
            if any {
                self.paint_all();
                return None;
            }
        }

        if matches!(self.selection.phase, SelectionPhase::Selected) {
            #[cfg(feature = "drawing")]
            if matches!(
                key,
                Key::Named(NamedKey::Delete) | Key::Named(NamedKey::Backspace)
            ) {
                if self.drawing.delete_selected() {
                    self.paint_all();
                }
                return None;
            }

            if self.ctrl_held()
                && matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("c"))
            {
                return match self.crop_with_drawings() {
                    Ok(image) => Some(SessionOutcome::Copied { image }),
                    Err(_) => Some(SessionOutcome::Cancelled),
                };
            }

            #[cfg(feature = "drawing")]
            if self.ctrl_held()
                && matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("z"))
            {
                self.drawing.undo();
                self.paint_all();
                return None;
            }
        }

        let _ = text;
        None
    }

    /// Start move / resize / rotate / endpoint drag on the focused shape.
    #[cfg(feature = "drawing")]
    fn try_begin_shape_adjust(&mut self, desktop: (i32, i32)) -> bool {
        let Some(sel_idx) = self.drawing.selected else {
            return false;
        };
        let Some(shape) = self.drawing.shapes.get(sel_idx) else {
            return false;
        };
        if let Some(end) = shape.hit_endpoint(desktop) {
            let _ = self.drawing.begin_endpoint_drag(end);
            self.overlay.set_cursor(CursorIcon::Crosshair);
            return true;
        }
        if shape.hit_rotate_handle(desktop) {
            let _ = self.drawing.begin_rotate_selected(desktop);
            self.overlay.set_cursor(CursorIcon::Crosshair);
            return true;
        }
        if let Some(handle) = shape.hit_rect_handle(desktop) {
            let _ = self.drawing.begin_resize_selected(handle, desktop);
            self.overlay.set_cursor(cursor_for_rect_handle(handle));
            return true;
        }
        if let Some(bounds) = shape.rect_bounds() {
            let on_body = if shape.filled() || shape.is_rotated() {
                shape.hits_stroke(desktop)
            } else {
                shape_hit_border(bounds, desktop)
            };
            if on_body {
                let _ = self.drawing.begin_move_selected(desktop);
                self.overlay.set_cursor(CursorIcon::Move);
                return true;
            }
        } else if shape.hits_stroke(desktop) {
            let _ = self.drawing.begin_move_selected(desktop);
            self.overlay.set_cursor(CursorIcon::Move);
            return true;
        }
        false
    }

    #[cfg(feature = "drawing")]
    fn hover_cursor_for_selected(&self, desktop: (i32, i32)) -> Option<CursorIcon> {
        let sel_idx = self.drawing.selected?;
        let shape = self.drawing.shapes.get(sel_idx)?;
        if shape.hit_endpoint(desktop).is_some() || shape.hit_rotate_handle(desktop) {
            return Some(CursorIcon::Crosshair);
        }
        if let Some(h) = shape.hit_rect_handle(desktop) {
            return Some(cursor_for_rect_handle(h));
        }
        if let Some(bounds) = shape.rect_bounds() {
            let on_body = if shape.filled() || shape.is_rotated() {
                shape.hits_stroke(desktop)
            } else {
                shape_hit_border(bounds, desktop)
            };
            if on_body {
                return Some(CursorIcon::Move);
            }
        } else if shape.hits_stroke(desktop) {
            return Some(CursorIcon::Move);
        }
        None
    }

    fn update_hover_cursor(&self, desktop: (i32, i32)) {
        #[cfg(feature = "drawing")]
        if self.palette.hit_test(desktop).is_some() {
            self.overlay.set_cursor(CursorIcon::Default);
            return;
        }

        match self.selection.hit_test(desktop) {
            SelectionHit::Handle(handle) => {
                self.overlay.set_cursor(cursor_for_handle(handle));
            }
            SelectionHit::Border => {
                self.overlay.set_cursor(CursorIcon::Move);
            }
            SelectionHit::Interior | SelectionHit::Outside => {
                #[cfg(feature = "drawing")]
                {
                    if let Some(cursor) = self.hover_cursor_for_selected(desktop) {
                        self.overlay.set_cursor(cursor);
                        return;
                    }
                    if matches!(self.drawing.ui_tool, UiTool::Pointer) {
                        if self.drawing.hit_shape_index(desktop).is_some() {
                            self.overlay.set_cursor(CursorIcon::Move);
                        } else {
                            self.overlay.set_cursor(CursorIcon::Default);
                        }
                    } else {
                        self.overlay.set_cursor(CursorIcon::Crosshair);
                    }
                }
                #[cfg(not(feature = "drawing"))]
                {
                    self.overlay.set_cursor(CursorIcon::Crosshair);
                }
            }
        }
    }

    fn crop_selection(&self) -> Result<BgraImage, String> {
        let rect = self
            .selection
            .normalized()
            .ok_or_else(|| "No selection".to_owned())?;
        crop_bgra(&self.parts, rect)
    }

    fn crop_with_drawings(&self) -> Result<BgraImage, String> {
        let mut image = self.crop_selection()?;
        #[cfg(feature = "drawing")]
        if let Some(sel) = self.selection.normalized() {
            let shapes = self.drawing.shapes_for_selection_crop(sel);
            crate::drawing::composite_shapes_bgra(&mut image, &shapes);
        }
        Ok(image)
    }
}

fn cursor_for_handle(handle: Handle) -> CursorIcon {
    match handle {
        Handle::N | Handle::S => CursorIcon::NsResize,
        Handle::E | Handle::W => CursorIcon::EwResize,
        Handle::Ne | Handle::Sw => CursorIcon::NeswResize,
        Handle::Nw | Handle::Se => CursorIcon::NwseResize,
    }
}

#[cfg(feature = "drawing")]
fn cursor_for_rect_handle(handle: RectHandle) -> CursorIcon {
    match handle {
        RectHandle::N | RectHandle::S => CursorIcon::NsResize,
        RectHandle::E | RectHandle::W => CursorIcon::EwResize,
        RectHandle::Ne | RectHandle::Sw => CursorIcon::NeswResize,
        RectHandle::Nw | RectHandle::Se => CursorIcon::NwseResize,
    }
}
