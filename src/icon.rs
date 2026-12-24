//! Own pixel-art icons (16px grid, integer-scaled). No Microsoft artwork:
//! every glyph is drawn from 1px quads in code, in the Win98 palette.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Bounds, IntoElement, ParentElement, Styled, canvas, fill, point, px, size,
};

use crate::theme::{Rgb, Scheme};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconKind {
    Folder,
    FolderOpen,
    File,
    Computer,
    Drive,
    Trash,
    Network,
    Document,
    Image,
    Music,
    Help,
    Warning,
    Error,
    Info,
    Question,
    Printer,
    Search,
    Settings,
    User,
    Clock,
    Calendar,
    Star,
    Heart,
    Disk,
    Cd,
    Globe,
    Mail,
    Key,
    Lock,
    Play,
    Pause,
    Stop,
    Back,
    Forward,
    Up,
    Cut,
    Copy,
    Paste,
    Delete,
    Properties,
    Views,
    Undo,
    Desktop,
    Explorer,
    Floppy,
    Go,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PaintMode {
    Normal,
    /// Disabled toolbar look: gray shades (emboss shadow drawn first).
    Gray,
    /// All-white silhouette for the emboss offset pass.
    Silhouette,
}

struct Painter {
    ox: f32,
    oy: f32,
    unit: f32,
    mode: PaintMode,
}

impl Painter {
    fn c(&self, color: Rgb) -> Rgb {
        match self.mode {
            PaintMode::Normal => color,
            PaintMode::Silhouette => WHITE,
            PaintMode::Gray => {
                // Collapse to the two grays the original disabled
                // icons use: dark parts stay mid-gray, light parts
                // merge into the face so only the shape reads.
                let v = (color.r() as u32 * 3 + color.g() as u32 * 6 + color.b() as u32) / 10;
                if v < 160 {
                    Rgb(0x808080)
                } else {
                    Rgb(0xc0c0c0)
                }
            }
        }
    }
    fn rect(&self, w: &mut gpui_kit::Window, x: f32, y: f32, rw: f32, rh: f32, color: Rgb) {
        // Snap edges to whole pixels: at 24px (unit 1.5) fractional
        // quads would antialias into a blur the original never had.
        let x0 = (self.ox + x * self.unit).round();
        let y0 = (self.oy + y * self.unit).round();
        let x1 = (self.ox + (x + rw) * self.unit).round();
        let y1 = (self.oy + (y + rh) * self.unit).round();
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        w.paint_quad(fill(
            Bounds::new(point(px(x0), px(y0)), size(px(x1 - x0), px(y1 - y0))),
            self.c(color),
        ));
    }
    fn frame(&self, w: &mut gpui_kit::Window, x: f32, y: f32, rw: f32, rh: f32, color: Rgb) {
        self.rect(w, x, y, rw, 1.0, color);
        self.rect(w, x, y + rh - 1.0, rw, 1.0, color);
        self.rect(w, x, y, 1.0, rh, color);
        self.rect(w, x + rw - 1.0, y, 1.0, rh, color);
    }
    /// Row bitmap: `#` = ink, at grid offset (`ox`, `oy`).
    fn rows(&self, w: &mut gpui_kit::Window, rows: &[&str], ox: f32, oy: f32, color: Rgb) {
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if ch == '#' {
                    self.rect(w, ox + x as f32, oy + y as f32, 1.0, 1.0, color);
                }
            }
        }
    }
    /// Filled disc from explicit row widths. The old sqrt scan with a
    /// half-integer center (7.5, 7.5) snapped into uneven row heights
    /// and a pointy top/bottom; these tables are the standard pixel
    /// circles for each diameter.
    fn disc(&self, w: &mut gpui_kit::Window, cx: f32, cy: f32, r: f32, color: Rgb) {
        let widths: &[f32] = match r.round() as i32 {
            2 => &[2.0, 4.0, 4.0, 2.0],
            3 => &[2.0, 4.0, 6.0, 6.0, 4.0, 2.0],
            4 => &[4.0, 6.0, 8.0, 8.0, 8.0, 8.0, 6.0, 4.0],
            5 => &[4.0, 8.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 8.0, 4.0],
            6 => &[
                6.0, 8.0, 10.0, 12.0, 12.0, 12.0, 12.0, 12.0, 12.0, 10.0, 8.0, 6.0,
            ],
            7 => &[
                6.0, 10.0, 12.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0, 14.0, 12.0, 10.0, 6.0,
            ],
            10 => &[
                8.0, 12.0, 16.0, 18.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0,
                20.0, 18.0, 16.0, 12.0, 8.0, 8.0,
            ],
            _ => {
                // Generic fallback: integer-center scan.
                let (cx, cy) = (cx.round(), cy.round());
                let mut y = -r;
                while y <= r {
                    let half = (r * r - y * y).sqrt().floor();
                    self.rect(w, cx - half, cy + y, half * 2.0 + 1.0, 1.0, color);
                    y += 1.0;
                }
                return;
            }
        };
        let d = widths.len() as f32;
        let left = cx.round() - d / 2.0;
        let top = cy.round() - d / 2.0;
        for (i, rw) in widths.iter().enumerate() {
            self.rect(w, left + (d - rw) / 2.0, top + i as f32, *rw, 1.0, color);
        }
    }
}

const BLACK: Rgb = Rgb(0x000000);
const WHITE: Rgb = Rgb(0xffffff);
const NAVY: Rgb = Rgb(0x000080);
const BLUE: Rgb = Rgb(0x1084d0);
const TEAL: Rgb = Rgb(0x008080);
const YELLOW: Rgb = Rgb(0xffd860);
const YELLOW_L: Rgb = Rgb(0xfff0b0);
const YELLOW_D: Rgb = Rgb(0xd8a820);
const RED: Rgb = Rgb(0xc00000);
const GREEN: Rgb = Rgb(0x008000);
const GRAY: Rgb = Rgb(0x808080);
const LGRAY: Rgb = Rgb(0xc0c0c0);
const PINK: Rgb = Rgb(0xffc0c0);
const BROWN: Rgb = Rgb(0x804000);

fn draw(kind: IconKind, p: &Painter, w: &mut gpui_kit::Window, scheme: Scheme) {
    match kind {
        IconKind::Folder | IconKind::FolderOpen => {
            // Back panel + tab.
            p.rect(w, 1.0, 3.0, 6.0, 3.0, YELLOW_D);
            p.frame(w, 1.0, 3.0, 6.0, 3.0, BLACK);
            p.rect(w, 1.0, 5.0, 14.0, 3.0, YELLOW_D);
            p.frame(w, 1.0, 5.0, 14.0, 3.0, BLACK);
            if kind == IconKind::FolderOpen {
                p.rect(w, 3.0, 6.0, 10.0, 3.0, WHITE);
                // Front flap leaning toward the viewer: integer row
                // spans narrowing downward, black edge pixels.
                for (y, x, rw) in [
                    (9.0, 1.0, 14.0),
                    (10.0, 1.0, 14.0),
                    (11.0, 2.0, 12.0),
                    (12.0, 2.0, 12.0),
                    (13.0, 3.0, 10.0),
                ] {
                    p.rect(w, x, y, rw, 1.0, YELLOW);
                    p.rect(w, x, y, 1.0, 1.0, BLACK);
                    p.rect(w, x + rw - 1.0, y, 1.0, 1.0, BLACK);
                }
                p.rect(w, 3.0, 13.0, 10.0, 1.0, BLACK);
                p.rect(w, 2.0, 10.0, 12.0, 1.0, YELLOW_L);
            } else {
                // Front face with a light top edge.
                p.rect(w, 1.0, 7.0, 14.0, 7.0, YELLOW);
                p.frame(w, 1.0, 7.0, 14.0, 7.0, BLACK);
                p.rect(w, 2.0, 8.0, 12.0, 1.0, YELLOW_L);
            }
        }
        IconKind::File | IconKind::Document => {
            p.rect(w, 3.0, 1.0, 9.0, 14.0, WHITE);
            p.frame(w, 3.0, 1.0, 9.0, 14.0, BLACK);
            // Folded corner.
            p.rect(w, 9.0, 1.0, 3.0, 3.0, LGRAY);
            p.rect(w, 9.0, 1.0, 1.0, 3.0, BLACK);
            p.rect(w, 9.0, 3.0, 3.0, 1.0, BLACK);
            for i in 0..4 {
                p.rect(w, 5.0, 6.0 + i as f32 * 2.0, 5.0, 1.0, NAVY);
            }
            if kind == IconKind::Document {
                p.rect(w, 5.0, 3.0, 3.0, 1.0, RED);
            }
        }
        IconKind::Computer | IconKind::Desktop => {
            p.rect(w, 2.0, 1.0, 12.0, 10.0, LGRAY);
            p.frame(w, 2.0, 1.0, 12.0, 10.0, BLACK);
            p.rect(w, 3.0, 2.0, 10.0, 7.0, TEAL);
            p.rect(w, 4.0, 3.0, 4.0, 1.0, WHITE);
            if kind == IconKind::Desktop {
                p.rect(w, 8.0, 5.0, 4.0, 3.0, YELLOW);
                p.frame(w, 8.0, 5.0, 4.0, 3.0, BLACK);
            }
            p.rect(w, 6.0, 11.0, 4.0, 2.0, LGRAY);
            p.frame(w, 6.0, 11.0, 4.0, 2.0, BLACK);
            p.rect(w, 3.0, 13.0, 10.0, 2.0, LGRAY);
            p.frame(w, 3.0, 13.0, 10.0, 2.0, BLACK);
        }
        IconKind::Drive | IconKind::Disk => {
            p.rect(w, 1.0, 5.0, 14.0, 7.0, LGRAY);
            p.frame(w, 1.0, 5.0, 14.0, 7.0, BLACK);
            p.rect(w, 2.0, 6.0, 12.0, 1.0, WHITE);
            p.rect(w, 3.0, 8.0, 7.0, 2.0, GRAY);
            p.frame(w, 3.0, 8.0, 7.0, 2.0, BLACK);
            p.rect(w, 12.0, 9.0, 2.0, 1.0, GREEN);
            if kind == IconKind::Disk {
                p.rect(w, 4.0, 1.0, 8.0, 4.0, NAVY);
                p.frame(w, 4.0, 1.0, 8.0, 4.0, BLACK);
                p.rect(w, 6.0, 2.0, 4.0, 2.0, WHITE);
            }
        }
        IconKind::Floppy => {
            p.rect(w, 2.0, 1.0, 12.0, 14.0, NAVY);
            p.frame(w, 2.0, 1.0, 12.0, 14.0, BLACK);
            p.rect(w, 5.0, 1.0, 6.0, 5.0, LGRAY);
            p.frame(w, 5.0, 1.0, 6.0, 5.0, BLACK);
            p.rect(w, 8.0, 2.0, 2.0, 3.0, BLACK);
            p.rect(w, 4.0, 9.0, 8.0, 5.0, WHITE);
            p.frame(w, 4.0, 9.0, 8.0, 5.0, BLACK);
            p.rect(w, 5.0, 11.0, 6.0, 1.0, BLUE);
        }
        IconKind::Explorer => {
            // Folder with a magnifier over its lower right.
            p.rect(w, 0.0, 3.0, 6.0, 3.0, YELLOW_D);
            p.frame(w, 0.0, 3.0, 6.0, 3.0, BLACK);
            p.rect(w, 0.0, 5.0, 13.0, 9.0, YELLOW);
            p.frame(w, 0.0, 5.0, 13.0, 9.0, BLACK);
            p.rect(w, 1.0, 6.0, 11.0, 1.0, YELLOW_L);
            p.disc(w, 10.0, 10.0, 4.0, BLACK);
            p.disc(w, 10.0, 10.0, 3.0, Rgb(0xbfe8ff));
            p.rect(w, 8.0, 8.0, 2.0, 1.0, WHITE);
            for i in 0..3 {
                p.rect(w, 13.0 + i as f32, 13.0 + i as f32, 2.0, 2.0, BROWN);
            }
        }
        IconKind::Trash => {
            p.rect(w, 6.0, 1.0, 4.0, 2.0, GRAY);
            p.frame(w, 6.0, 1.0, 4.0, 2.0, BLACK);
            p.rect(w, 3.0, 3.0, 10.0, 2.0, GRAY);
            p.frame(w, 3.0, 3.0, 10.0, 2.0, BLACK);
            for (y, x, rw) in [
                (5.0, 4.0, 8.0),
                (6.0, 4.0, 8.0),
                (7.0, 4.0, 8.0),
                (8.0, 4.0, 8.0),
                (9.0, 4.0, 8.0),
                (10.0, 4.0, 8.0),
                (11.0, 5.0, 6.0),
                (12.0, 5.0, 6.0),
                (13.0, 5.0, 6.0),
            ] {
                p.rect(w, x, y, rw, 1.0, LGRAY);
                p.rect(w, x, y, 1.0, 1.0, BLACK);
                p.rect(w, x + rw - 1.0, y, 1.0, 1.0, BLACK);
            }
            p.rect(w, 5.0, 13.0, 6.0, 1.0, BLACK);
            for x in [6.0, 8.0, 10.0] {
                p.rect(w, x, 6.0, 1.0, 6.0, GRAY);
            }
        }
        IconKind::Network | IconKind::Globe => {
            p.disc(w, 8.0, 8.0, 6.0, BLUE);
            // Equator and meridian, clipped inside the disc.
            p.rect(w, 2.0, 7.0, 12.0, 1.0, WHITE);
            p.rect(w, 7.0, 2.0, 1.0, 12.0, WHITE);
            p.rect(w, 4.0, 4.0, 2.0, 1.0, WHITE);
            p.rect(w, 10.0, 11.0, 2.0, 1.0, WHITE);
            if kind == IconKind::Network {
                p.rect(w, 11.0, 11.0, 4.0, 4.0, LGRAY);
                p.frame(w, 11.0, 11.0, 4.0, 4.0, BLACK);
                p.rect(w, 12.0, 12.0, 2.0, 1.0, TEAL);
            }
        }
        IconKind::Image => {
            p.rect(w, 1.0, 2.0, 14.0, 12.0, WHITE);
            p.frame(w, 1.0, 2.0, 14.0, 12.0, BLACK);
            p.disc(w, 5.0, 5.0, 2.0, YELLOW_D);
            // Two integer mountain slopes.
            for (y, x, rw) in [
                (12.0, 2.0, 12.0),
                (11.0, 2.0, 11.0),
                (10.0, 3.0, 9.0),
                (9.0, 4.0, 7.0),
                (8.0, 5.0, 5.0),
                (7.0, 6.0, 3.0),
            ] {
                p.rect(w, x, y, rw, 1.0, GREEN);
            }
            for (y, x, rw) in [(12.0, 9.0, 5.0), (11.0, 10.0, 4.0), (10.0, 11.0, 3.0)] {
                p.rect(w, x, y, rw, 1.0, TEAL);
            }
        }
        IconKind::Music => {
            p.rect(w, 10.0, 2.0, 2.0, 10.0, BLACK);
            p.rect(w, 10.0, 2.0, 5.0, 3.0, BLACK);
            p.disc(w, 8.0, 12.0, 3.0, BLACK);
            p.rect(w, 5.0, 5.0, 2.0, 8.0, NAVY);
            p.disc(w, 3.0, 13.0, 2.0, NAVY);
        }
        IconKind::Help | IconKind::Question => {
            p.disc(w, 8.0, 8.0, 7.0, NAVY);
            p.rows(
                w,
                &[
                    "....####....",
                    "...##..##...",
                    ".......##...",
                    "......##....",
                    ".....##.....",
                    ".....##.....",
                    "............",
                    ".....##.....",
                    ".....##.....",
                ],
                2.0,
                3.0,
                WHITE,
            );
        }
        IconKind::Warning => {
            // Integer triangle rows, black edge pixels, exclamation.
            for (y, x, rw) in [
                (2.0, 7.0, 2.0),
                (3.0, 7.0, 2.0),
                (4.0, 6.0, 4.0),
                (5.0, 6.0, 4.0),
                (6.0, 5.0, 6.0),
                (7.0, 5.0, 6.0),
                (8.0, 4.0, 8.0),
                (9.0, 4.0, 8.0),
                (10.0, 3.0, 10.0),
                (11.0, 3.0, 10.0),
                (12.0, 2.0, 12.0),
                (13.0, 1.0, 14.0),
            ] {
                p.rect(w, x, y, rw, 1.0, YELLOW);
                p.rect(w, x, y, 1.0, 1.0, BLACK);
                p.rect(w, x + rw - 1.0, y, 1.0, 1.0, BLACK);
            }
            p.rect(w, 1.0, 13.0, 14.0, 1.0, BLACK);
            p.rect(w, 7.0, 6.0, 2.0, 4.0, BLACK);
            p.rect(w, 7.0, 11.0, 2.0, 2.0, BLACK);
        }
        IconKind::Error => {
            p.disc(w, 8.0, 8.0, 7.0, RED);
            p.rows(
                w,
                &[
                    "##......##",
                    ".##....##.",
                    "..##..##..",
                    "...####...",
                    "...####...",
                    "..##..##..",
                    ".##....##.",
                    "##......##",
                ],
                3.0,
                4.0,
                WHITE,
            );
        }
        IconKind::Info => {
            p.disc(w, 8.0, 8.0, 7.0, BLUE);
            p.rect(w, 7.0, 4.0, 2.0, 2.0, WHITE);
            p.rect(w, 7.0, 7.0, 2.0, 5.0, WHITE);
        }
        IconKind::Printer => {
            p.rect(w, 4.0, 1.0, 8.0, 5.0, WHITE);
            p.frame(w, 4.0, 1.0, 8.0, 5.0, BLACK);
            p.rect(w, 1.0, 6.0, 14.0, 5.0, LGRAY);
            p.frame(w, 1.0, 6.0, 14.0, 5.0, BLACK);
            p.rect(w, 12.0, 8.0, 1.0, 1.0, GREEN);
            p.rect(w, 4.0, 10.0, 8.0, 5.0, WHITE);
            p.frame(w, 4.0, 10.0, 8.0, 5.0, BLACK);
            p.rect(w, 5.0, 12.0, 6.0, 1.0, NAVY);
        }
        IconKind::Search => {
            p.disc(w, 7.0, 7.0, 5.0, BLUE);
            p.disc(w, 7.0, 7.0, 3.0, WHITE);
            p.rect(w, 5.0, 5.0, 2.0, 1.0, Rgb(0xbfe8ff));
            for i in 0..4 {
                p.rect(w, 11.0 + i as f32, 11.0 + i as f32, 2.0, 2.0, BROWN);
            }
        }
        IconKind::Settings => {
            // Gear: teeth at the cardinals and diagonals, disc, hole.
            for (x, y) in [
                (7.0, 0.0),
                (7.0, 13.0),
                (0.0, 7.0),
                (13.0, 7.0),
                (2.0, 2.0),
                (11.0, 2.0),
                (2.0, 11.0),
                (11.0, 11.0),
            ] {
                p.rect(w, x, y, 2.0, 2.0, GRAY);
            }
            p.disc(w, 8.0, 8.0, 5.0, GRAY);
            p.disc(w, 8.0, 8.0, 2.0, scheme.control);
        }
        IconKind::User => {
            p.disc(w, 8.0, 5.0, 3.0, PINK);
            p.rect(w, 3.0, 10.0, 10.0, 5.0, NAVY);
            p.frame(w, 3.0, 10.0, 10.0, 5.0, BLACK);
            p.rect(w, 7.0, 10.0, 2.0, 5.0, WHITE);
        }
        IconKind::Clock => {
            p.disc(w, 8.0, 8.0, 7.0, BLACK);
            p.disc(w, 8.0, 8.0, 5.0, WHITE);
            p.rect(w, 7.0, 4.0, 1.0, 4.0, BLACK);
            p.rect(w, 7.0, 7.0, 4.0, 1.0, BLACK);
            p.rect(w, 7.0, 7.0, 2.0, 2.0, BLACK);
        }
        IconKind::Calendar => {
            p.rect(w, 1.0, 2.0, 14.0, 12.0, WHITE);
            p.frame(w, 1.0, 2.0, 14.0, 12.0, BLACK);
            p.rect(w, 1.0, 2.0, 14.0, 3.0, NAVY);
            for x in [4.0, 11.0] {
                p.rect(w, x, 1.0, 1.0, 3.0, GRAY);
            }
            for r in 0..3 {
                for c in 0..4 {
                    p.rect(
                        w,
                        3.0 + c as f32 * 3.0,
                        7.0 + r as f32 * 2.0,
                        2.0,
                        1.0,
                        GRAY,
                    );
                }
            }
            p.rect(w, 9.0, 9.0, 2.0, 1.0, RED);
        }
        IconKind::Star => {
            p.rows(
                w,
                &[
                    ".......##.......",
                    ".......##.......",
                    "......####......",
                    "......####......",
                    ".##############.",
                    "..############..",
                    "....########....",
                    ".....######.....",
                    "....###..###....",
                    "...###....###...",
                    "...##......##...",
                ],
                0.0,
                1.0,
                YELLOW_D,
            );
        }
        IconKind::Heart => {
            p.rows(
                w,
                &[
                    ".####....####.",
                    "######..######",
                    "##############",
                    "##############",
                    ".############.",
                    "..##########..",
                    "...########...",
                    "....######....",
                    ".....####.....",
                    "......##......",
                ],
                1.0,
                2.0,
                RED,
            );
        }
        IconKind::Cd => {
            p.disc(w, 8.0, 8.0, 7.0, LGRAY);
            p.disc(w, 8.0, 8.0, 2.0, WHITE);
            p.rect(w, 3.0, 3.0, 4.0, 2.0, BLUE);
            p.rect(w, 10.0, 11.0, 3.0, 2.0, PINK);
        }
        IconKind::Mail => {
            p.rect(w, 1.0, 3.0, 14.0, 10.0, WHITE);
            p.frame(w, 1.0, 3.0, 14.0, 10.0, BLACK);
            // Envelope flap: integer V.
            for (y, lx, rx) in [
                (3.0, 1.0, 14.0),
                (4.0, 2.0, 13.0),
                (5.0, 3.0, 12.0),
                (6.0, 4.0, 11.0),
                (7.0, 5.0, 10.0),
                (8.0, 6.0, 9.0),
            ] {
                p.rect(w, lx, y, 1.0, 1.0, NAVY);
                p.rect(w, rx, y, 1.0, 1.0, NAVY);
            }
            p.rect(w, 7.0, 9.0, 2.0, 1.0, NAVY);
        }
        IconKind::Key => {
            p.disc(w, 5.0, 10.0, 4.0, YELLOW_D);
            p.disc(w, 5.0, 10.0, 2.0, scheme.control);
            // Shaft diagonal, 2px thick, with two teeth.
            for i in 0..7 {
                p.rect(w, 7.0 + i as f32, 8.0 - i as f32, 2.0, 2.0, YELLOW_D);
            }
            p.rect(w, 12.0, 4.0, 3.0, 2.0, YELLOW_D);
            p.rect(w, 10.0, 6.0, 2.0, 3.0, YELLOW_D);
        }
        IconKind::Lock => {
            p.frame(w, 5.0, 2.0, 6.0, 6.0, GRAY);
            p.rect(w, 3.0, 7.0, 10.0, 8.0, YELLOW_D);
            p.frame(w, 3.0, 7.0, 10.0, 8.0, BLACK);
            p.rect(w, 7.0, 9.0, 2.0, 3.0, BLACK);
        }
        IconKind::Play => {
            for (y, rw) in [
                (3.0, 1.0),
                (4.0, 2.0),
                (5.0, 3.0),
                (6.0, 4.0),
                (7.0, 5.0),
                (8.0, 5.0),
                (9.0, 4.0),
                (10.0, 3.0),
                (11.0, 2.0),
                (12.0, 1.0),
            ] {
                p.rect(w, 5.0, y, rw, 1.0, GREEN);
            }
        }
        IconKind::Pause => {
            p.rect(w, 3.0, 2.0, 4.0, 12.0, NAVY);
            p.rect(w, 9.0, 2.0, 4.0, 12.0, NAVY);
        }
        IconKind::Stop => {
            p.rect(w, 3.0, 3.0, 10.0, 10.0, RED);
            p.frame(w, 3.0, 3.0, 10.0, 10.0, BLACK);
        }
        IconKind::Back | IconKind::Forward | IconKind::Go => {
            // Chunky arrow as explicit row spans (the old fractional
            // head slope snapped into irregular steps). Back is drawn
            // pointing left; Forward/Go mirror it.
            let color = if kind == IconKind::Go {
                GREEN
            } else {
                Rgb(0x404040)
            };
            let flip = kind != IconKind::Back;
            for (y, x, rw) in [
                (3.0, 8.0, 2.0),
                (4.0, 6.0, 4.0),
                (5.0, 4.0, 6.0),
                (6.0, 2.0, 12.0),
                (7.0, 2.0, 12.0),
                (8.0, 2.0, 12.0),
                (9.0, 2.0, 12.0),
                (10.0, 4.0, 6.0),
                (11.0, 6.0, 4.0),
                (12.0, 8.0, 2.0),
            ] {
                let x = if flip { 16.0 - x - rw } else { x };
                p.rect(w, x, y, rw, 1.0, color);
            }
        }
        IconKind::Up => {
            // Folder with a green up arrow on its face. The old head
            // widened upward (a funnel pointing down).
            p.rect(w, 1.0, 4.0, 6.0, 3.0, YELLOW_D);
            p.frame(w, 1.0, 4.0, 6.0, 3.0, BLACK);
            p.rect(w, 1.0, 6.0, 14.0, 8.0, YELLOW);
            p.frame(w, 1.0, 6.0, 14.0, 8.0, BLACK);
            for (y, x, rw) in [
                (7.0, 7.0, 2.0),
                (8.0, 6.0, 4.0),
                (9.0, 5.0, 6.0),
                (10.0, 7.0, 2.0),
                (11.0, 7.0, 2.0),
                (12.0, 7.0, 2.0),
            ] {
                p.rect(w, x, y, rw, 1.0, GREEN);
            }
        }
        IconKind::Undo => {
            // Curved arrow: arc over the top, head pointing left at
            // the lower left.
            let color = Rgb(0x404040);
            for (y, x, rw) in [
                (3.0, 6.0, 5.0),
                (4.0, 4.0, 9.0),
                (5.0, 3.0, 3.0),
                (5.0, 11.0, 2.0),
                (6.0, 3.0, 2.0),
                (6.0, 11.0, 2.0),
                (7.0, 3.0, 2.0),
                (7.0, 11.0, 2.0),
                (8.0, 3.0, 2.0),
                (8.0, 11.0, 2.0),
                (9.0, 2.0, 4.0),
                (10.0, 2.0, 5.0),
                (11.0, 3.0, 4.0),
                (12.0, 5.0, 2.0),
            ] {
                p.rect(w, x, y, rw, 1.0, color);
            }
        }
        IconKind::Cut => {
            // Scissors: ring handles on the left (outline only, so the
            // toolbar face shows through), blades crossing to the right.
            for top in [1.0, 10.0] {
                p.rect(w, 2.0, top, 3.0, 1.0, GRAY);
                p.rect(w, 2.0, top + 4.0, 3.0, 1.0, GRAY);
                p.rect(w, 1.0, top + 1.0, 1.0, 3.0, GRAY);
                p.rect(w, 5.0, top + 1.0, 1.0, 3.0, GRAY);
            }
            let blade = Rgb(0x404040);
            for i in 0..8 {
                // Bottom handle to top-right tip.
                p.rect(w, 5.0 + i as f32, 10.0 - i as f32, 2.0, 1.0, blade);
                // Top handle to bottom-right tip.
                p.rect(w, 5.0 + i as f32, 5.0 + i as f32, 2.0, 1.0, blade);
            }
        }
        IconKind::Copy => {
            p.rect(w, 6.0, 1.0, 8.0, 11.0, WHITE);
            p.frame(w, 6.0, 1.0, 8.0, 11.0, BLACK);
            p.rect(w, 2.0, 4.0, 8.0, 11.0, WHITE);
            p.frame(w, 2.0, 4.0, 8.0, 11.0, BLACK);
            for i in 0..3 {
                p.rect(w, 4.0, 7.0 + i as f32 * 2.0, 4.0, 1.0, NAVY);
            }
        }
        IconKind::Paste => {
            // Clipboard: board, clip, paper with lines.
            p.rect(w, 3.0, 2.0, 10.0, 13.0, YELLOW);
            p.frame(w, 3.0, 2.0, 10.0, 13.0, BLACK);
            p.rect(w, 6.0, 0.0, 4.0, 3.0, GRAY);
            p.frame(w, 6.0, 0.0, 4.0, 3.0, BLACK);
            p.rect(w, 5.0, 5.0, 6.0, 8.0, WHITE);
            p.frame(w, 5.0, 5.0, 6.0, 8.0, BLACK);
            for i in 0..3 {
                p.rect(w, 6.0, 7.0 + i as f32 * 2.0, 4.0, 1.0, NAVY);
            }
        }
        IconKind::Delete => {
            p.rows(
                w,
                &[
                    "##........##",
                    ".##......##.",
                    "..##....##..",
                    "...##..##...",
                    "....####....",
                    "....####....",
                    "...##..##...",
                    "..##....##..",
                    ".##......##.",
                    "##........##",
                ],
                2.0,
                3.0,
                Rgb(0x404040),
            );
        }
        IconKind::Properties => {
            p.rect(w, 3.0, 1.0, 10.0, 14.0, WHITE);
            p.frame(w, 3.0, 1.0, 10.0, 14.0, BLACK);
            for i in 0..3 {
                let y = 4.0 + i as f32 * 4.0;
                // Small red check + navy line.
                p.rect(w, 5.0, y + 1.0, 1.0, 1.0, RED);
                p.rect(w, 6.0, y + 2.0, 1.0, 1.0, RED);
                p.rect(w, 7.0, y, 1.0, 2.0, RED);
                p.rect(w, 9.0, y + 1.0, 3.0, 1.0, NAVY);
            }
        }
        IconKind::Views => {
            // Details list: header bar + icon/text rows.
            p.rect(w, 2.0, 2.0, 12.0, 12.0, WHITE);
            p.frame(w, 2.0, 2.0, 12.0, 12.0, BLACK);
            p.rect(w, 2.0, 2.0, 12.0, 3.0, LGRAY);
            p.frame(w, 2.0, 2.0, 12.0, 3.0, BLACK);
            for r in 0..3 {
                let y = 6.0 + r as f32 * 3.0;
                p.rect(w, 3.0, y, 2.0, 2.0, YELLOW_D);
                p.rect(w, 6.0, y, 6.0, 1.0, NAVY);
                p.rect(w, 6.0, y + 1.0, 4.0, 1.0, GRAY);
            }
        }
    }
}

/// Native 24px artwork for the kinds used at 24px (Explorer toolbar,
/// start menu). Scaling the 16px grid by 1.5 snapped every 1px detail
/// to alternating 1px/2px steps — the main source of the rough look.
/// Returns false for kinds without a 24px variant (caller falls back
/// to the scaled 16px grid).
fn draw24(kind: IconKind, p: &Painter, w: &mut gpui_kit::Window, scheme: Scheme) -> bool {
    match kind {
        IconKind::Back | IconKind::Forward | IconKind::Go => {
            let color = if kind == IconKind::Go {
                GREEN
            } else {
                Rgb(0x404040)
            };
            let flip = kind != IconKind::Back;
            for (y, x, rw) in [
                (4.0, 11.0, 3.0),
                (5.0, 9.0, 5.0),
                (6.0, 7.0, 7.0),
                (7.0, 5.0, 9.0),
                (8.0, 3.0, 18.0),
                (9.0, 3.0, 18.0),
                (10.0, 3.0, 18.0),
                (11.0, 3.0, 18.0),
                (12.0, 3.0, 18.0),
                (13.0, 3.0, 18.0),
                (14.0, 3.0, 18.0),
                (15.0, 3.0, 18.0),
                (16.0, 5.0, 9.0),
                (17.0, 7.0, 7.0),
                (18.0, 9.0, 5.0),
                (19.0, 11.0, 3.0),
            ] {
                let x = if flip { 24.0 - x - rw } else { x };
                p.rect(w, x, y, rw, 1.0, color);
            }
        }
        IconKind::Up => {
            p.rect(w, 2.0, 5.0, 9.0, 4.0, YELLOW_D);
            p.frame(w, 2.0, 5.0, 9.0, 4.0, BLACK);
            p.rect(w, 2.0, 8.0, 20.0, 13.0, YELLOW);
            p.frame(w, 2.0, 8.0, 20.0, 13.0, BLACK);
            p.rect(w, 3.0, 9.0, 18.0, 1.0, YELLOW_L);
            for (y, x, rw) in [
                (10.0, 11.0, 2.0),
                (11.0, 10.0, 4.0),
                (12.0, 9.0, 6.0),
                (13.0, 8.0, 8.0),
                (14.0, 11.0, 2.0),
                (15.0, 11.0, 2.0),
                (16.0, 11.0, 2.0),
                (17.0, 11.0, 2.0),
                (18.0, 11.0, 2.0),
            ] {
                p.rect(w, x, y, rw, 1.0, GREEN);
            }
        }
        IconKind::Folder | IconKind::FolderOpen => {
            p.rect(w, 2.0, 4.0, 9.0, 4.0, YELLOW_D);
            p.frame(w, 2.0, 4.0, 9.0, 4.0, BLACK);
            p.rect(w, 2.0, 7.0, 20.0, 4.0, YELLOW_D);
            p.frame(w, 2.0, 7.0, 20.0, 4.0, BLACK);
            if kind == IconKind::FolderOpen {
                p.rect(w, 4.0, 8.0, 16.0, 4.0, WHITE);
                for (y, x, rw) in [
                    (12.0, 2.0, 20.0),
                    (13.0, 2.0, 20.0),
                    (14.0, 2.0, 20.0),
                    (15.0, 3.0, 18.0),
                    (16.0, 3.0, 18.0),
                    (17.0, 4.0, 16.0),
                    (18.0, 4.0, 16.0),
                    (19.0, 5.0, 14.0),
                ] {
                    p.rect(w, x, y, rw, 1.0, YELLOW);
                    p.rect(w, x, y, 1.0, 1.0, BLACK);
                    p.rect(w, x + rw - 1.0, y, 1.0, 1.0, BLACK);
                }
                p.rect(w, 5.0, 19.0, 14.0, 1.0, BLACK);
                p.rect(w, 3.0, 13.0, 18.0, 1.0, YELLOW_L);
            } else {
                p.rect(w, 2.0, 10.0, 20.0, 10.0, YELLOW);
                p.frame(w, 2.0, 10.0, 20.0, 10.0, BLACK);
                p.rect(w, 3.0, 11.0, 18.0, 1.0, YELLOW_L);
            }
        }
        IconKind::Cut => {
            for top in [2.0, 15.0] {
                p.rect(w, 3.0, top, 4.0, 2.0, GRAY);
                p.rect(w, 3.0, top + 5.0, 4.0, 2.0, GRAY);
                p.rect(w, 2.0, top + 2.0, 2.0, 3.0, GRAY);
                p.rect(w, 7.0, top + 2.0, 2.0, 3.0, GRAY);
            }
            let blade = Rgb(0x404040);
            for i in 0..12 {
                p.rect(w, 8.0 + i as f32, 15.0 - i as f32, 3.0, 2.0, blade);
                p.rect(w, 8.0 + i as f32, 7.0 + i as f32, 3.0, 2.0, blade);
            }
        }
        IconKind::Copy => {
            p.rect(w, 9.0, 2.0, 12.0, 16.0, WHITE);
            p.frame(w, 9.0, 2.0, 12.0, 16.0, BLACK);
            p.rect(w, 3.0, 6.0, 12.0, 16.0, WHITE);
            p.frame(w, 3.0, 6.0, 12.0, 16.0, BLACK);
            for i in 0..4 {
                p.rect(w, 6.0, 10.0 + i as f32 * 3.0, 6.0, 1.0, NAVY);
            }
        }
        IconKind::Paste => {
            p.rect(w, 5.0, 3.0, 14.0, 19.0, YELLOW);
            p.frame(w, 5.0, 3.0, 14.0, 19.0, BLACK);
            p.rect(w, 9.0, 1.0, 6.0, 4.0, GRAY);
            p.frame(w, 9.0, 1.0, 6.0, 4.0, BLACK);
            p.rect(w, 8.0, 8.0, 8.0, 11.0, WHITE);
            p.frame(w, 8.0, 8.0, 8.0, 11.0, BLACK);
            for i in 0..3 {
                p.rect(w, 10.0, 11.0 + i as f32 * 3.0, 4.0, 1.0, NAVY);
            }
        }
        IconKind::Undo => {
            let color = Rgb(0x404040);
            for (y, x, rw) in [
                (4.0, 9.0, 8.0),
                (5.0, 6.0, 13.0),
                (6.0, 5.0, 4.0),
                (6.0, 16.0, 3.0),
                (7.0, 4.0, 3.0),
                (7.0, 17.0, 3.0),
                (8.0, 4.0, 3.0),
                (8.0, 17.0, 3.0),
                (9.0, 4.0, 3.0),
                (9.0, 17.0, 3.0),
                (10.0, 4.0, 3.0),
                (10.0, 17.0, 3.0),
                (11.0, 4.0, 3.0),
                (11.0, 17.0, 3.0),
                (12.0, 3.0, 6.0),
                (13.0, 3.0, 7.0),
                (14.0, 4.0, 6.0),
                (15.0, 6.0, 4.0),
                (16.0, 8.0, 2.0),
            ] {
                p.rect(w, x, y, rw, 1.0, color);
            }
        }
        IconKind::Delete => {
            p.rows(
                w,
                &[
                    "###..........###",
                    ".###........###.",
                    "..###......###..",
                    "...###....###...",
                    "....###..###....",
                    ".....######.....",
                    ".....######.....",
                    "....###..###....",
                    "...###....###...",
                    "..###......###..",
                    ".###........###.",
                    "###..........###",
                ],
                4.0,
                6.0,
                Rgb(0x404040),
            );
        }
        IconKind::Properties => {
            p.rect(w, 5.0, 2.0, 14.0, 20.0, WHITE);
            p.frame(w, 5.0, 2.0, 14.0, 20.0, BLACK);
            for i in 0..3 {
                let y = 6.0 + i as f32 * 5.0;
                p.rect(w, 8.0, y + 1.0, 1.0, 2.0, RED);
                p.rect(w, 9.0, y + 2.0, 1.0, 2.0, RED);
                p.rect(w, 10.0, y, 1.0, 3.0, RED);
                p.rect(w, 13.0, y + 1.0, 4.0, 1.0, NAVY);
            }
        }
        IconKind::Views => {
            p.rect(w, 3.0, 3.0, 18.0, 18.0, WHITE);
            p.frame(w, 3.0, 3.0, 18.0, 18.0, BLACK);
            p.rect(w, 3.0, 3.0, 18.0, 4.0, LGRAY);
            p.frame(w, 3.0, 3.0, 18.0, 4.0, BLACK);
            for r in 0..3 {
                let y = 9.0 + r as f32 * 4.0;
                p.rect(w, 5.0, y, 3.0, 3.0, YELLOW_D);
                p.rect(w, 10.0, y, 8.0, 1.0, NAVY);
                p.rect(w, 10.0, y + 2.0, 6.0, 1.0, GRAY);
            }
        }
        IconKind::Document | IconKind::File => {
            p.rect(w, 5.0, 2.0, 13.0, 20.0, WHITE);
            p.frame(w, 5.0, 2.0, 13.0, 20.0, BLACK);
            p.rect(w, 14.0, 2.0, 4.0, 4.0, LGRAY);
            p.rect(w, 14.0, 2.0, 1.0, 4.0, BLACK);
            p.rect(w, 14.0, 5.0, 4.0, 1.0, BLACK);
            if kind == IconKind::Document {
                p.rect(w, 8.0, 5.0, 4.0, 1.0, RED);
            }
            for i in 0..5 {
                p.rect(w, 8.0, 9.0 + i as f32 * 3.0, 7.0, 1.0, NAVY);
            }
        }
        IconKind::Settings => {
            for (x, y) in [
                (11.0, 1.0),
                (11.0, 20.0),
                (1.0, 11.0),
                (20.0, 11.0),
                (4.0, 4.0),
                (17.0, 4.0),
                (4.0, 17.0),
                (17.0, 17.0),
            ] {
                p.rect(w, x, y, 3.0, 3.0, GRAY);
            }
            p.disc(w, 12.0, 12.0, 7.0, GRAY);
            p.disc(w, 12.0, 12.0, 3.0, scheme.control);
        }
        IconKind::Search => {
            p.disc(w, 10.0, 10.0, 7.0, BLUE);
            p.disc(w, 10.0, 10.0, 5.0, WHITE);
            p.rect(w, 7.0, 7.0, 3.0, 1.0, Rgb(0xbfe8ff));
            for i in 0..5 {
                p.rect(w, 16.0 + i as f32, 16.0 + i as f32, 3.0, 3.0, BROWN);
            }
        }
        IconKind::Help | IconKind::Question => {
            p.disc(w, 12.0, 12.0, 10.0, NAVY);
            p.rows(
                w,
                &[
                    "...######...",
                    "..##....##..",
                    "........##..",
                    ".......##...",
                    "......##....",
                    ".....##.....",
                    ".....##.....",
                    "............",
                    ".....##.....",
                    ".....##.....",
                ],
                6.0,
                6.0,
                WHITE,
            );
        }
        IconKind::Play => {
            for (y, rw) in [
                (5.0, 2.0),
                (6.0, 3.0),
                (7.0, 5.0),
                (8.0, 6.0),
                (9.0, 8.0),
                (10.0, 9.0),
                (11.0, 11.0),
                (12.0, 11.0),
                (13.0, 9.0),
                (14.0, 8.0),
                (15.0, 6.0),
                (16.0, 5.0),
                (17.0, 3.0),
                (18.0, 2.0),
            ] {
                p.rect(w, 7.0, y, rw, 1.0, GREEN);
            }
        }
        IconKind::Stop => {
            p.rect(w, 5.0, 5.0, 14.0, 14.0, RED);
            p.frame(w, 5.0, 5.0, 14.0, 14.0, BLACK);
        }
        IconKind::Computer | IconKind::Desktop => {
            p.rect(w, 3.0, 2.0, 18.0, 15.0, LGRAY);
            p.frame(w, 3.0, 2.0, 18.0, 15.0, BLACK);
            p.rect(w, 5.0, 4.0, 14.0, 10.0, TEAL);
            p.rect(w, 6.0, 5.0, 6.0, 1.0, WHITE);
            p.rect(w, 9.0, 17.0, 6.0, 2.0, LGRAY);
            p.frame(w, 9.0, 17.0, 6.0, 2.0, BLACK);
            p.rect(w, 5.0, 19.0, 14.0, 3.0, LGRAY);
            p.frame(w, 5.0, 19.0, 14.0, 3.0, BLACK);
        }
        _ => return false,
    }
    true
}

/// Draw an icon at `size` px (16 = 1x grid, 32 = 2x; 24 uses native
/// 24px artwork where available). `grayscale` renders the
/// disabled-toolbar variant.
pub fn icon(kind: IconKind, size: f32, scheme: Scheme, grayscale: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let width = f32::from(bounds.size.width);
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            // At exactly 24px, kinds with native 24px artwork draw on
            // a 24 grid (unit 1); everything else scales the 16 grid.
            let native24 = (width - 24.0).abs() < 0.01;
            let unit = if native24 { 1.0 } else { width / 16.0 };
            let paint = |p: &Painter, window: &mut gpui_kit::Window| {
                if native24 && draw24(kind, p, window, scheme) {
                    return;
                }
                // Fallback at 24px: scale the 16 grid by 1.5.
                if native24 {
                    let scaled = Painter {
                        ox: p.ox,
                        oy: p.oy,
                        unit: 1.5,
                        mode: p.mode,
                    };
                    draw(kind, &scaled, window, scheme);
                } else {
                    draw(kind, p, window, scheme);
                }
            };
            if grayscale {
                // Emboss: white silhouette offset (+1,+1) first.
                let shadow = Painter {
                    ox: ox + 1.0,
                    oy: oy + 1.0,
                    unit,
                    mode: PaintMode::Silhouette,
                };
                paint(&shadow, window);
            }
            let p = Painter {
                ox,
                oy,
                unit,
                mode: if grayscale {
                    PaintMode::Gray
                } else {
                    PaintMode::Normal
                },
            };
            paint(&p, window);
        },
    )
    .w(px(size))
    .h(px(size))
    .flex_none()
    .into_any_element()
}

/// PictureBox: sunken frame holding an icon (or empty), classic style.
#[derive(gpui_kit::IntoElement)]
pub struct PictureBox {
    scheme: Scheme,
    kind: Option<IconKind>,
    width: f32,
    height: f32,
    sunken: bool,
}

impl PictureBox {
    pub fn new(scheme: Scheme) -> Self {
        Self {
            scheme,
            kind: None,
            width: 64.0,
            height: 64.0,
            sunken: true,
        }
    }
    pub fn icon(mut self, kind: IconKind) -> Self {
        self.kind = Some(kind);
        self
    }
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }
    pub fn sunken(mut self, sunken: bool) -> Self {
        self.sunken = sunken;
        self
    }
}

impl gpui_kit::RenderOnce for PictureBox {
    fn render(self, _window: &mut gpui_kit::Window, _cx: &mut gpui_kit::App) -> impl IntoElement {
        let scheme = self.scheme;
        // Snap to a whole multiple of the 16px grid: a fractional
        // scale (56px in a 64px box = 3.5x) made every detail uneven.
        let fit = (self.width.min(self.height) - 8.0).max(16.0);
        let icon_size = (fit / 16.0).floor().max(1.0) * 16.0;
        gpui_kit::div()
            .relative()
            .w(px(self.width))
            .h(px(self.height))
            .bg(scheme.window)
            .flex()
            .items_center()
            .justify_center()
            .when_some(self.kind, |d, kind| {
                d.child(icon(kind, icon_size, scheme, false))
            })
            .when(self.sunken, |d| {
                d.child(crate::bevel::bevel_overlay(
                    crate::bevel::BevelStyle::Sunken,
                    scheme,
                ))
            })
    }
}
