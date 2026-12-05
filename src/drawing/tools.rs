//! Tool selection for the annotation toolkit.

/// Toolbar tools for the region overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UiTool {
    #[default]
    Pointer,
    Rectangle,
    Line,
    Arrow,
    Circle,
    Freehand,
}

impl UiTool {
    pub fn is_draw_tool(self) -> bool {
        !matches!(self, UiTool::Pointer)
    }

    pub fn to_shape_tool(self) -> Option<Tool> {
        match self {
            UiTool::Pointer => None,
            UiTool::Rectangle => Some(Tool::Rectangle),
            UiTool::Line => Some(Tool::Line),
            UiTool::Arrow => Some(Tool::Arrow),
            UiTool::Circle => Some(Tool::Circle),
            UiTool::Freehand => Some(Tool::Freehand),
        }
    }
}

/// Full Phase-2 toolkit (kept for editor / future shapes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(dead_code)]
pub enum Tool {
    #[default]
    Rectangle,
    Line,
    Arrow,
    Circle,
    Freehand,
    Text,
}

impl Tool {
    #[allow(dead_code)]
    pub const ALL: [Tool; 6] = [
        Tool::Rectangle,
        Tool::Line,
        Tool::Arrow,
        Tool::Circle,
        Tool::Freehand,
        Tool::Text,
    ];

    #[cfg(feature = "editor")]
    pub fn label(self) -> &'static str {
        match self {
            Tool::Rectangle => "Rect",
            Tool::Line => "Line",
            Tool::Arrow => "Arrow",
            Tool::Circle => "Circle",
            Tool::Freehand => "Pen",
            Tool::Text => "Text",
        }
    }
}
