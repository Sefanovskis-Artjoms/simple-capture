//! Colour parse/convert helpers (xRGB `0x00RRGGBB`).

pub const DEFAULT_STROKE_COLOR: u32 = 0x00E0_2020;

pub const COLOR_PRESETS: [u32; 6] = [
    0x00E0_2020, // red
    0x0020_A020, // green
    0x0020_40E0, // blue
    0x00E0_E020, // yellow
    0x00E0_20E0, // magenta
    0x0020_C0E0, // cyan
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorFormat {
    #[default]
    Hex,
    Rgb,
    Hsl,
}

impl ColorFormat {
    pub fn next(self) -> Self {
        match self {
            ColorFormat::Hex => ColorFormat::Rgb,
            ColorFormat::Rgb => ColorFormat::Hsl,
            ColorFormat::Hsl => ColorFormat::Hex,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ColorFormat::Hex => "Hex",
            ColorFormat::Rgb => "RGB",
            ColorFormat::Hsl => "HSL",
        }
    }

    pub fn field_count(self) -> usize {
        match self {
            ColorFormat::Hex => 1,
            ColorFormat::Rgb | ColorFormat::Hsl => 3,
        }
    }
}

pub fn pack_rgb(r: u8, g: u8, b: u8) -> u32 {
    (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

pub fn unpack_rgb(color: u32) -> (u8, u8, u8) {
    (
        ((color >> 16) & 0xFF) as u8,
        ((color >> 8) & 0xFF) as u8,
        (color & 0xFF) as u8,
    )
}

pub fn format_hex(color: u32) -> String {
    let (r, g, b) = unpack_rgb(color);
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub fn parse_hex(text: &str) -> Option<u32> {
    let t = text.trim();
    let t = t.strip_prefix('#').unwrap_or(t);
    if t.len() != 6 || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&t[0..2], 16).ok()?;
    let g = u8::from_str_radix(&t[2..4], 16).ok()?;
    let b = u8::from_str_radix(&t[4..6], 16).ok()?;
    Some(pack_rgb(r, g, b))
}

pub fn parse_rgb_channel(text: &str) -> Option<u8> {
    let v: i32 = text.trim().parse().ok()?;
    if (0..=255).contains(&v) {
        Some(v as u8)
    } else {
        None
    }
}

pub fn parse_hue(text: &str) -> Option<u16> {
    let v: i32 = text.trim().parse().ok()?;
    if (0..=360).contains(&v) {
        Some(v as u16)
    } else {
        None
    }
}

pub fn parse_percent(text: &str) -> Option<u8> {
    let v: i32 = text.trim().parse().ok()?;
    if (0..=100).contains(&v) {
        Some(v as u8)
    } else {
        None
    }
}

/// RGB → HSL with H in 0..=360, S/L in 0..=100.
pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-9 {
        return (0, 0, (l * 100.0).round() as u8);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - rf).abs() < 1e-9 {
        let mut hv = (gf - bf) / d;
        if gf < bf {
            hv += 6.0;
        }
        hv
    } else if (max - gf).abs() < 1e-9 {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    } / 6.0;
    (
        (h * 360.0).round().clamp(0.0, 360.0) as u16,
        (s * 100.0).round().clamp(0.0, 100.0) as u8,
        (l * 100.0).round().clamp(0.0, 100.0) as u8,
    )
}

pub fn hsl_to_rgb(h: u16, s: u8, l: u8) -> (u8, u8, u8) {
    let h = (h as f64).clamp(0.0, 360.0) / 360.0;
    let s = (s as f64).clamp(0.0, 100.0) / 100.0;
    let l = (l as f64).clamp(0.0, 100.0) / 100.0;
    if s < 1e-9 {
        let v = (l * 255.0).round() as u8;
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let r = hue_to_rgb(p, q, h + 1.0 / 3.0);
    let g = hue_to_rgb(p, q, h);
    let b = hue_to_rgb(p, q, h - 1.0 / 3.0);
    (
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
    )
}

fn hue_to_rgb(p: f64, q: f64, mut t: f64) -> f64 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 1.0 / 2.0 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    p
}

pub fn format_fields(format: ColorFormat, color: u32) -> [String; 3] {
    let (r, g, b) = unpack_rgb(color);
    match format {
        ColorFormat::Hex => [format_hex(color), String::new(), String::new()],
        ColorFormat::Rgb => [r.to_string(), g.to_string(), b.to_string()],
        ColorFormat::Hsl => {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            [h.to_string(), s.to_string(), l.to_string()]
        }
    }
}

/// Try to parse the current format’s field texts into a colour.
pub fn parse_fields(format: ColorFormat, fields: &[String; 3]) -> Option<u32> {
    match format {
        ColorFormat::Hex => parse_hex(&fields[0]),
        ColorFormat::Rgb => {
            let r = parse_rgb_channel(&fields[0])?;
            let g = parse_rgb_channel(&fields[1])?;
            let b = parse_rgb_channel(&fields[2])?;
            Some(pack_rgb(r, g, b))
        }
        ColorFormat::Hsl => {
            let h = parse_hue(&fields[0])?;
            let s = parse_percent(&fields[1])?;
            let l = parse_percent(&fields[2])?;
            let (r, g, b) = hsl_to_rgb(h, s, l);
            Some(pack_rgb(r, g, b))
        }
    }
}
