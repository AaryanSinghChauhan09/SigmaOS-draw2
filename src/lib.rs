//! SigmaOS-draw2 — vector drawing document model.
//!
//! SVG path-data parser (M/L/H/V/C/S/Q/T/A/Z), shape model,
//! bounding-box computation, and SVG serialization.
//! Inspired by librsvg/Inkscape path conventions.

use std::collections::BTreeMap;

/// Configuration for SigmaOS-draw2
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub enabled: bool,
    pub version: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            enabled: true,
            version: String::from("0.1.0"),
        }
    }
}

pub fn init(config: Config) -> Result<String, String> {
    if !config.enabled {
        return Err(String::from("Component is disabled"));
    }
    Ok(format!("SigmaOS-draw2 v{} initialised", config.version))
}

// ---------- path data ----------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCmd {
    MoveTo {
        x: f64,
        y: f64,
    },
    LineTo {
        x: f64,
        y: f64,
    },
    HorizLine {
        x: f64,
    },
    VertLine {
        y: f64,
    },
    Cubic {
        c1x: f64,
        c1y: f64,
        c2x: f64,
        c2y: f64,
        x: f64,
        y: f64,
    },
    SmoothCubic {
        x: f64,
        y: f64,
    },
    Quad {
        cx: f64,
        cy: f64,
        x: f64,
        y: f64,
    },
    SmoothQuad {
        x: f64,
        y: f64,
    },
    Arc {
        rx: f64,
        ry: f64,
        rot: f64,
        large: bool,
        sweep: bool,
        x: f64,
        y: f64,
    },
    Close,
}

#[derive(Debug, Clone)]
pub struct Path {
    pub commands: Vec<PathCmd>,
}

/// Tokenize path data into numbers and command letters.
fn tokenize(d: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let b = d.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_whitespace() || c == ',' {
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() {
            out.push(c.to_string());
            i += 1;
            continue;
        }
        // number: optional sign, digits, ., exponent
        let start = i;
        if c == '-' || c == '+' {
            i += 1;
        }
        while i < b.len() && ((b[i] as char).is_ascii_digit() || b[i] == b'.') {
            i += 1;
        }
        if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            i += 1;
            if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                i += 1;
            }
            while i < b.len() && (b[i] as char).is_ascii_digit() {
                i += 1;
            }
        }
        if i == start {
            return Err(format!("bad path char {c:?}"));
        }
        out.push(d[start..i].to_string());
    }
    Ok(out)
}

/// Parse SVG path `d` attribute.
pub fn parse_path(d: &str) -> Result<Path, String> {
    let toks = tokenize(d)?;
    let mut cmds = Vec::new();
    let mut i = 0;
    let mut cur = 'M';
    // implicit lineto after moveto
    let mut implicit_l: Option<char> = None;
    while i < toks.len() {
        if toks[i]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        {
            cur = toks[i].chars().next().unwrap();
            i += 1;
            implicit_l = match cur {
                'M' => Some('L'),
                'm' => Some('l'),
                _ => None,
            };
            if cur == 'Z' || cur == 'z' {
                cmds.push(PathCmd::Close);
                continue;
            }
        } else if let Some(l) = implicit_l {
            cur = l;
        } else {
            return Err("path data must start with command".into());
        }
        let rel = cur.is_ascii_lowercase();
        let c = cur.to_ascii_uppercase();
        let num = |i: &mut usize| -> Result<f64, String> {
            let t = toks.get(*i).ok_or("missing number")?;
            *i += 1;
            t.parse().map_err(|_| format!("bad number {t}"))
        };
        match c {
            'M' | 'L' => {
                let (mut x, mut y) = (num(&mut i)?, num(&mut i)?);
                if rel {
                    x += last_x(&cmds);
                    y += last_y(&cmds);
                }
                cmds.push(if c == 'M' && !rel || c == 'M' && rel {
                    // first M is moveto; subsequent coord pairs are lineto
                    if cmds.is_empty() {
                        PathCmd::MoveTo { x, y }
                    } else {
                        PathCmd::LineTo { x, y }
                    }
                } else {
                    PathCmd::LineTo { x, y }
                });
            }
            'H' => {
                let mut x = num(&mut i)?;
                if rel {
                    x += last_x(&cmds);
                }
                cmds.push(PathCmd::HorizLine { x });
            }
            'V' => {
                let mut y = num(&mut i)?;
                if rel {
                    y += last_y(&cmds);
                }
                cmds.push(PathCmd::VertLine { y });
            }
            'C' => {
                let (mut x1, mut y1, mut x2, mut y2, mut x, mut y) = (
                    num(&mut i)?,
                    num(&mut i)?,
                    num(&mut i)?,
                    num(&mut i)?,
                    num(&mut i)?,
                    num(&mut i)?,
                );
                if rel {
                    let (lx, ly) = (last_x(&cmds), last_y(&cmds));
                    x1 += lx;
                    y1 += ly;
                    x2 += lx;
                    y2 += ly;
                    x += lx;
                    y += ly;
                }
                cmds.push(PathCmd::Cubic {
                    c1x: x1,
                    c1y: y1,
                    c2x: x2,
                    c2y: y2,
                    x,
                    y,
                });
            }
            'S' => {
                let (mut x2, mut y2, mut x, mut y) =
                    (num(&mut i)?, num(&mut i)?, num(&mut i)?, num(&mut i)?);
                if rel {
                    let (lx, ly) = (last_x(&cmds), last_y(&cmds));
                    x2 += lx;
                    y2 += ly;
                    x += lx;
                    y += ly;
                }
                cmds.push(PathCmd::SmoothCubic { x, y }); // control inferred at render
                let _ = (x2, y2);
            }
            'Q' => {
                let (mut cx, mut cy, mut x, mut y) =
                    (num(&mut i)?, num(&mut i)?, num(&mut i)?, num(&mut i)?);
                if rel {
                    let (lx, ly) = (last_x(&cmds), last_y(&cmds));
                    cx += lx;
                    cy += ly;
                    x += lx;
                    y += ly;
                }
                cmds.push(PathCmd::Quad { cx, cy, x, y });
            }
            'T' => {
                let (mut x, mut y) = (num(&mut i)?, num(&mut i)?);
                if rel {
                    x += last_x(&cmds);
                    y += last_y(&cmds);
                }
                cmds.push(PathCmd::SmoothQuad { x, y });
            }
            'A' => {
                let (rx, ry, rot) = (num(&mut i)?, num(&mut i)?, num(&mut i)?);
                // arc flags are single digits; tokenizer may merge "01" —
                // take them as two flag digits from a raw token.
                let flag_tok = toks.get(i).ok_or("missing arc flags")?;
                i += 1;
                let digits: Vec<char> = flag_tok.chars().filter(|c| c.is_ascii_digit()).collect();
                let large = digits.first() == Some(&'1');
                let sweep = digits.get(1) == Some(&'1');
                let (mut x, mut y) = (num(&mut i)?, num(&mut i)?);
                if rel {
                    x += last_x(&cmds);
                    y += last_y(&cmds);
                }
                cmds.push(PathCmd::Arc {
                    rx,
                    ry,
                    rot,
                    large,
                    sweep,
                    x,
                    y,
                });
            }
            other => return Err(format!("unsupported command {other}")),
        }
    }
    Ok(Path { commands: cmds })
}

fn last_x(cmds: &[PathCmd]) -> f64 {
    cmds.iter()
        .rev()
        .find_map(|c| match c {
            PathCmd::MoveTo { x, .. }
            | PathCmd::LineTo { x, .. }
            | PathCmd::Cubic { x, .. }
            | PathCmd::SmoothCubic { x, .. }
            | PathCmd::Quad { x, .. }
            | PathCmd::SmoothQuad { x, .. }
            | PathCmd::Arc { x, .. } => Some(*x),
            PathCmd::HorizLine { x } => Some(*x),
            _ => None,
        })
        .unwrap_or(0.0)
}

fn last_y(cmds: &[PathCmd]) -> f64 {
    cmds.iter()
        .rev()
        .find_map(|c| match c {
            PathCmd::MoveTo { y, .. }
            | PathCmd::LineTo { y, .. }
            | PathCmd::Cubic { y, .. }
            | PathCmd::SmoothCubic { y, .. }
            | PathCmd::Quad { y, .. }
            | PathCmd::SmoothQuad { y, .. }
            | PathCmd::Arc { y, .. } => Some(*y),
            PathCmd::VertLine { y } => Some(*y),
            _ => None,
        })
        .unwrap_or(0.0)
}

/// Flatten path to polyline points (curves sampled at 16 segs).
pub fn flatten(path: &Path) -> Vec<(f64, f64)> {
    let mut pts = Vec::new();
    let (mut cx, mut cy) = (0.0, 0.0);
    let (mut sx, mut sy) = (0.0, 0.0);
    for cmd in &path.commands {
        match *cmd {
            PathCmd::MoveTo { x, y } => {
                cx = x;
                cy = y;
                sx = x;
                sy = y;
                pts.push((x, y));
            }
            PathCmd::LineTo { x, y } => {
                cx = x;
                cy = y;
                pts.push((x, y));
            }
            PathCmd::HorizLine { x } => {
                cx = x;
                pts.push((x, cy));
            }
            PathCmd::VertLine { y } => {
                cy = y;
                pts.push((cx, y));
            }
            PathCmd::Cubic {
                c1x,
                c1y,
                c2x,
                c2y,
                x,
                y,
            } => {
                for i in 1..=16 {
                    let t = i as f64 / 16.0;
                    let mt = 1.0 - t;
                    let px = mt * mt * mt * cx
                        + 3.0 * mt * mt * t * c1x
                        + 3.0 * mt * t * t * c2x
                        + t * t * t * x;
                    let py = mt * mt * mt * cy
                        + 3.0 * mt * mt * t * c1y
                        + 3.0 * mt * t * t * c2y
                        + t * t * t * y;
                    pts.push((px, py));
                }
                cx = x;
                cy = y;
            }
            PathCmd::Quad {
                cx: qx,
                cy: qy,
                x,
                y,
            } => {
                for i in 1..=16 {
                    let t = i as f64 / 16.0;
                    let mt = 1.0 - t;
                    pts.push((
                        mt * mt * cx + 2.0 * mt * t * qx + t * t * x,
                        mt * mt * cy + 2.0 * mt * t * qy + t * t * y,
                    ));
                }
                cx = x;
                cy = y;
            }
            PathCmd::SmoothCubic { x, y } | PathCmd::SmoothQuad { x, y } => {
                pts.push((x, y));
                cx = x;
                cy = y;
            }
            PathCmd::Arc { x, y, .. } => {
                cx = x;
                cy = y;
                pts.push((x, y));
            }
            PathCmd::Close => {
                pts.push((sx, sy));
                cx = sx;
                cy = sy;
            }
        }
    }
    pts
}

/// Bounding box of flattened path.
pub fn bounds(path: &Path) -> Option<(f64, f64, f64, f64)> {
    let pts = flatten(path);
    if pts.is_empty() {
        return None;
    }
    let mut minx = f64::INFINITY;
    let mut miny = f64::INFINITY;
    let mut maxx = f64::NEG_INFINITY;
    let mut maxy = f64::NEG_INFINITY;
    for (x, y) in pts {
        minx = minx.min(x);
        miny = miny.min(y);
        maxx = maxx.max(x);
        maxy = maxy.max(y);
    }
    Some((minx, miny, maxx, maxy))
}

// ---------- document model ----------

#[derive(Debug, Clone)]
pub struct Shape {
    pub id: String,
    pub kind: ShapeKind,
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub stroke_width: f64,
}

#[derive(Debug, Clone)]
pub enum ShapeKind {
    Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        rx: f64,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
    },
    Ellipse {
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
    },
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    },
    Path(Path),
    Text {
        x: f64,
        y: f64,
        content: String,
    },
}

#[derive(Debug, Default)]
pub struct Drawing {
    pub shapes: Vec<Shape>,
    pub width: f64,
    pub height: f64,
}

impl Drawing {
    pub fn new(width: f64, height: f64) -> Self {
        Self {
            shapes: Vec::new(),
            width,
            height,
        }
    }

    pub fn add(&mut self, kind: ShapeKind) -> usize {
        self.shapes.push(Shape {
            id: format!("shape{}", self.shapes.len()),
            kind,
            fill: None,
            stroke: None,
            stroke_width: 1.0,
        });
        self.shapes.len() - 1
    }

    pub fn remove(&mut self, idx: usize) -> Option<Shape> {
        if idx < self.shapes.len() {
            Some(self.shapes.remove(idx))
        } else {
            None
        }
    }

    /// Document bounds across all shapes.
    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let mut acc: Option<(f64, f64, f64, f64)> = None;
        let mut merge = |b: (f64, f64, f64, f64)| {
            acc = Some(match acc {
                None => b,
                Some((x0, y0, x1, y1)) => (x0.min(b.0), y0.min(b.1), x1.max(b.2), y1.max(b.3)),
            });
        };
        for s in &self.shapes {
            let b = match &s.kind {
                ShapeKind::Rect { x, y, w, h, .. } => Some((*x, *y, x + w, y + h)),
                ShapeKind::Circle { cx, cy, r } => Some((cx - r, cy - r, cx + r, cy + r)),
                ShapeKind::Ellipse { cx, cy, rx, ry } => Some((cx - rx, cy - ry, cx + rx, cy + ry)),
                ShapeKind::Line { x1, y1, x2, y2 } => {
                    Some((x1.min(*x2), y1.min(*y2), x1.max(*x2), y1.max(*y2)))
                }
                ShapeKind::Path(p) => bounds(p),
                ShapeKind::Text { x, y, .. } => Some((*x, *y - 10.0, x + 50.0, *y + 5.0)),
            };
            if let Some(b) = b {
                merge(b);
            }
        }
        acc
    }

    /// Serialize to SVG.
    pub fn to_svg(&self) -> String {
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
            self.width, self.height, self.width, self.height
        );
        for sh in &self.shapes {
            let style = match (&sh.fill, &sh.stroke) {
                (Some(f), Some(st)) => format!(
                    "fill=\"{f}\" stroke=\"{st}\" stroke-width=\"{}\"",
                    sh.stroke_width
                ),
                (Some(f), None) => format!("fill=\"{f}\""),
                (None, Some(st)) => format!(
                    "fill=\"none\" stroke=\"{st}\" stroke-width=\"{}\"",
                    sh.stroke_width
                ),
                (None, None) => "fill=\"none\"".to_string(),
            };
            match &sh.kind {
                ShapeKind::Rect { x, y, w, h, rx } => {
                    s.push_str(&format!("  <rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{rx}\" {style}/>\n"));
                }
                ShapeKind::Circle { cx, cy, r } => {
                    s.push_str(&format!(
                        "  <circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" {style}/>\n"
                    ));
                }
                ShapeKind::Ellipse { cx, cy, rx, ry } => {
                    s.push_str(&format!(
                        "  <ellipse cx=\"{cx}\" cy=\"{cy}\" rx=\"{rx}\" ry=\"{ry}\" {style}/>\n"
                    ));
                }
                ShapeKind::Line { x1, y1, x2, y2 } => {
                    s.push_str(&format!(
                        "  <line x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\" {style}/>\n"
                    ));
                }
                ShapeKind::Path(p) => {
                    let d = path_to_d(p);
                    s.push_str(&format!("  <path d=\"{d}\" {style}/>\n"));
                }
                ShapeKind::Text { x, y, content } => {
                    s.push_str(&format!(
                        "  <text x=\"{x}\" y=\"{y}\" {style}>{}</text>\n",
                        escape_xml(content)
                    ));
                }
            }
        }
        s.push_str("</svg>\n");
        s
    }
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Serialize path back to `d` string.
pub fn path_to_d(p: &Path) -> String {
    let mut s = String::new();
    for c in &p.commands {
        match *c {
            PathCmd::MoveTo { x, y } => s.push_str(&format!("M{x} {y} ")),
            PathCmd::LineTo { x, y } => s.push_str(&format!("L{x} {y} ")),
            PathCmd::HorizLine { x } => s.push_str(&format!("H{x} ")),
            PathCmd::VertLine { y } => s.push_str(&format!("V{y} ")),
            PathCmd::Cubic {
                c1x,
                c1y,
                c2x,
                c2y,
                x,
                y,
            } => s.push_str(&format!("C{c1x} {c1y} {c2x} {c2y} {x} {y} ")),
            PathCmd::SmoothCubic { x, y } => s.push_str(&format!("S{x} {y} ")),
            PathCmd::Quad { cx, cy, x, y } => s.push_str(&format!("Q{cx} {cy} {x} {y} ")),
            PathCmd::SmoothQuad { x, y } => s.push_str(&format!("T{x} {y} ")),
            PathCmd::Arc {
                rx, ry, rot, x, y, ..
            } => s.push_str(&format!("A{rx} {ry} {rot} 0 0 {x} {y} ")),
            PathCmd::Close => s.push('Z'),
        }
    }
    s.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        assert!(Config::default().enabled);
    }
    #[test]
    fn test_init_success() {
        assert!(init(Config::default()).is_ok());
    }
    #[test]
    fn test_init_disabled() {
        assert!(init(Config {
            enabled: false,
            ..Default::default()
        })
        .is_err());
    }

    #[test]
    fn parses_basic_path() {
        let p = parse_path("M10 20 L30 40 H50 V60 Z").unwrap();
        assert_eq!(p.commands.len(), 5);
        assert_eq!(p.commands[0], PathCmd::MoveTo { x: 10.0, y: 20.0 });
        assert_eq!(p.commands[4], PathCmd::Close);
    }

    #[test]
    fn relative_and_curves() {
        let p = parse_path("m10 10 l5 5 c1 2 3 4 5 6 q1 1 2 2 z").unwrap();
        // m is relative moveto → abs (10,10); l relative → (15,15)
        let pts = flatten(&p);
        assert!(pts
            .iter()
            .any(|&(x, y)| (x - 15.0).abs() < 1e-9 && (y - 15.0).abs() < 1e-9));
    }

    #[test]
    fn bounds_and_svg() {
        let mut d = Drawing::new(100.0, 100.0);
        d.add(ShapeKind::Rect {
            x: 10.0,
            y: 10.0,
            w: 50.0,
            h: 30.0,
            rx: 0.0,
        });
        d.add(ShapeKind::Circle {
            cx: 80.0,
            cy: 80.0,
            r: 10.0,
        });
        let b = d.bounds().unwrap();
        assert_eq!(b, (10.0, 10.0, 90.0, 90.0));
        let svg = d.to_svg();
        assert!(svg.contains("<rect"));
        assert!(svg.contains("<circle"));
    }
}
