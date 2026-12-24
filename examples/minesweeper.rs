//! gpui-98 Minesweeper sample: a playable Windows 98 マインスイーパ clone.
//!
//! LED mine counter and timer, smiley reset button, three difficulties
//! (初級 8x8/10, 中級 16x16/40, 上級 30x16/99), left-click open,
//! right-click flag (flag -> ? -> blank), both-buttons chord open,
//! first click always safe, flood fill, win/lose faces. All artwork
//! (digits, faces, flags, mines) is own pixel art drawn with 1px quads;
//! no Microsoft assets.
//!
//! Run: `cargo run --example minesweeper`
//! Capture helper: `GPUI98_MINES_LEVEL=beginner|intermediate|expert`
//! picks the starting difficulty; `GPUI98_MINES_DEMO=1` pre-opens a
//! deterministic mid-game position for screenshots.

use gpui_98::kit::{
    Bounds, Context, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Render, Styled, WeakEntity, Window, canvas, div, fill, point, px, size,
};
use gpui_98::prelude::*;
use gpui_98::{BevelStyle, IconKind, Rgb, Scheme, bevel_overlay};

// ------------------------------------------------------------ game model

#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Beginner,
    Intermediate,
    Expert,
}

impl Level {
    fn cols(self) -> usize {
        match self {
            Level::Beginner => 8,
            Level::Intermediate => 16,
            Level::Expert => 30,
        }
    }
    fn rows(self) -> usize {
        match self {
            Level::Beginner => 8,
            Level::Intermediate | Level::Expert => 16,
        }
    }
    fn mines(self) -> usize {
        match self {
            Level::Beginner => 10,
            Level::Intermediate => 40,
            Level::Expert => 99,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CellState {
    Covered,
    Flagged,
    Question,
    Open,
}

#[derive(Clone, Copy)]
struct Cell {
    mine: bool,
    state: CellState,
    /// Adjacent mine count, filled when mines are placed.
    around: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Ready, // mines not placed yet
    Playing,
    Won,
    Lost,
}

struct Game {
    level: Level,
    cells: Vec<Cell>,
    phase: Phase,
    flags: usize,
    opened: usize,
    /// Cell that exploded (red background), if any.
    exploded: Option<usize>,
    seconds: u32,
    /// Cells shown pressed while a button is held (preview).
    pressed: Vec<usize>,
    /// Face while pressing: surprised "o" mouth.
    pressing: bool,
    seed: u64,
}

impl Game {
    fn new(level: Level) -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9)
            | 1;
        Self {
            level,
            cells: vec![
                Cell {
                    mine: false,
                    state: CellState::Covered,
                    around: 0,
                };
                level.cols() * level.rows()
            ],
            phase: Phase::Ready,
            flags: 0,
            opened: 0,
            exploded: None,
            seconds: 0,
            pressed: Vec::new(),
            pressing: false,
            seed,
        }
    }

    fn reset(&mut self, level: Level) {
        let seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        *self = Game::new(level);
        self.seed = seed;
    }

    fn idx(&self, x: usize, y: usize) -> usize {
        y * self.level.cols() + x
    }

    fn neighbors(&self, i: usize) -> Vec<usize> {
        let cols = self.level.cols() as isize;
        let rows = self.level.rows() as isize;
        let (x, y) = (
            (i % self.level.cols()) as isize,
            (i / self.level.cols()) as isize,
        );
        let mut out = Vec::with_capacity(8);
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && nx < cols && ny < rows {
                    out.push((ny * cols + nx) as usize);
                }
            }
        }
        out
    }

    /// Place mines avoiding the first clicked cell and its neighbors,
    /// so the first click always opens an area (Win98 behaviour).
    fn place_mines(&mut self, safe: usize) {
        let total = self.cells.len();
        let mut banned = vec![false; total];
        banned[safe] = true;
        for n in self.neighbors(safe) {
            banned[n] = true;
        }
        let mut candidates: Vec<usize> = (0..total).filter(|&i| !banned[i]).collect();
        // xorshift64* shuffle; no external RNG dependency.
        let mut s = self.seed;
        let mut next = move || {
            s ^= s >> 12;
            s ^= s << 25;
            s ^= s >> 27;
            s.wrapping_mul(0x2545_f491_4f6c_dd1d)
        };
        for i in (1..candidates.len()).rev() {
            let j = (next() % (i as u64 + 1)) as usize;
            candidates.swap(i, j);
        }
        for &i in candidates.iter().take(self.level.mines()) {
            self.cells[i].mine = true;
        }
        for i in 0..total {
            if !self.cells[i].mine {
                self.cells[i].around = self
                    .neighbors(i)
                    .iter()
                    .filter(|&&n| self.cells[n].mine)
                    .count() as u8;
            }
        }
        self.phase = Phase::Playing;
    }

    fn open(&mut self, i: usize) {
        if matches!(self.phase, Phase::Won | Phase::Lost) {
            return;
        }
        if self.phase == Phase::Ready {
            self.place_mines(i);
        }
        if self.cells[i].state != CellState::Covered && self.cells[i].state != CellState::Question {
            return;
        }
        if self.cells[i].mine {
            self.cells[i].state = CellState::Open;
            self.exploded = Some(i);
            self.phase = Phase::Lost;
            return;
        }
        // Flood fill from zero cells.
        let mut stack = vec![i];
        while let Some(c) = stack.pop() {
            if self.cells[c].state == CellState::Open || self.cells[c].state == CellState::Flagged {
                continue;
            }
            self.cells[c].state = CellState::Open;
            self.opened += 1;
            if self.cells[c].around == 0 {
                for n in self.neighbors(c) {
                    if self.cells[n].state != CellState::Open {
                        stack.push(n);
                    }
                }
            }
        }
        if self.opened + self.level.mines() == self.cells.len() {
            self.phase = Phase::Won;
            // Auto-flag remaining mines, like the original.
            for cell in &mut self.cells {
                if cell.mine && cell.state != CellState::Flagged {
                    cell.state = CellState::Flagged;
                }
            }
            self.flags = self.level.mines();
        }
    }

    fn cycle_flag(&mut self, i: usize) {
        if matches!(self.phase, Phase::Won | Phase::Lost) {
            return;
        }
        match self.cells[i].state {
            CellState::Covered => {
                self.cells[i].state = CellState::Flagged;
                self.flags += 1;
            }
            CellState::Flagged => {
                self.cells[i].state = CellState::Question;
                self.flags -= 1;
            }
            CellState::Question => self.cells[i].state = CellState::Covered,
            CellState::Open => {}
        }
    }

    /// Both-buttons chord: on an open number whose flagged neighbors
    /// match the count, open the rest.
    fn chord(&mut self, i: usize) {
        if self.phase != Phase::Playing || self.cells[i].state != CellState::Open {
            return;
        }
        let neighbors = self.neighbors(i);
        let flagged = neighbors
            .iter()
            .filter(|&&n| self.cells[n].state == CellState::Flagged)
            .count();
        if flagged != self.cells[i].around as usize {
            return;
        }
        for n in neighbors {
            if self.cells[n].state == CellState::Covered
                || self.cells[n].state == CellState::Question
            {
                self.open(n);
                if self.phase == Phase::Lost {
                    return;
                }
            }
        }
    }

    fn counter(&self) -> i32 {
        self.level.mines() as i32 - self.flags as i32
    }
}

// ------------------------------------------------------------ pixel art

const BLACK: Rgb = Rgb(0x000000);
const WHITE: Rgb = Rgb(0xffffff);
const FACE_YELLOW: Rgb = Rgb(0xffff00);
const LED_RED: Rgb = Rgb(0xff0000);
const LED_OFF: Rgb = Rgb(0x400000);
const FLAG_RED: Rgb = Rgb(0xff0000);
const NUMBER_COLORS: [Rgb; 9] = [
    Rgb(0xc0c0c0),
    Rgb(0x0000ff), // 1 blue
    Rgb(0x007b00), // 2 green
    Rgb(0xff0000), // 3 red
    Rgb(0x00007b), // 4 navy
    Rgb(0x7b0000), // 5 maroon
    Rgb(0x007b7b), // 6 teal
    Rgb(0x000000), // 7 black
    Rgb(0x7b7b7b), // 8 gray
];

/// Seven-segment digit on an 11x21 grid (the classic LED size).
fn led_digit(value: Option<u8>, minus: bool) -> impl IntoElement {
    // segments: a b c d e f g
    let segs: [bool; 7] = if minus {
        [false, false, false, false, false, false, true]
    } else {
        match value {
            Some(0) => [true, true, true, true, true, true, false],
            Some(1) => [false, true, true, false, false, false, false],
            Some(2) => [true, true, false, true, true, false, true],
            Some(3) => [true, true, true, true, false, false, true],
            Some(4) => [false, true, true, false, false, true, true],
            Some(5) => [true, false, true, true, false, true, true],
            Some(6) => [true, false, true, true, true, true, true],
            Some(7) => [true, true, true, false, false, false, false],
            Some(8) => [true; 7],
            Some(9) => [true, true, true, true, false, true, true],
            _ => [false; 7],
        }
    };
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let quad = |dx: f32, dy: f32, w: f32, h: f32, color: Rgb, window: &mut Window| {
                window.paint_quad(fill(
                    Bounds::new(point(px(ox + dx), px(oy + dy)), size(px(w), px(h))),
                    color,
                ));
            };
            // (x, y, w, h) per segment on the 11x21 grid, 3px strokes
            // with angled ends approximated by inset rows.
            let rects: [(f32, f32, f32, f32); 7] = [
                (2.0, 0.0, 7.0, 3.0),  // a
                (8.0, 2.0, 3.0, 8.0),  // b
                (8.0, 11.0, 3.0, 8.0), // c
                (2.0, 18.0, 7.0, 3.0), // d
                (0.0, 11.0, 3.0, 8.0), // e
                (0.0, 2.0, 3.0, 8.0),  // f
                (2.0, 9.0, 7.0, 3.0),  // g
            ];
            for (i, &(x, y, w, h)) in rects.iter().enumerate() {
                quad(x, y, w, h, if segs[i] { LED_RED } else { LED_OFF }, window);
            }
        },
    )
    .w(px(11.0))
    .h(px(21.0))
    .flex_none()
}

/// Three-digit LED counter in a black sunken well (39x23 like Win98).
fn led_counter(value: i32, scheme: Scheme) -> impl IntoElement {
    let clamped = value.clamp(-99, 999);
    let digits: [(Option<u8>, bool); 3] = if clamped < 0 {
        let v = (-clamped) as u32;
        [
            (None, true),
            (Some((v / 10) as u8), false),
            (Some((v % 10) as u8), false),
        ]
    } else {
        let v = clamped as u32;
        [
            (Some((v / 100) as u8), false),
            (Some((v / 10 % 10) as u8), false),
            (Some((v % 10) as u8), false),
        ]
    };
    div()
        .relative()
        .w(px(41.0))
        .h(px(25.0))
        .flex_none()
        .bg(BLACK)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(2.0))
        .children(digits.into_iter().map(|(d, minus)| led_digit(d, minus)))
        .child(bevel_overlay(BevelStyle::Sunken, scheme))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    Smile,
    Pressed, // "o" mouth while a cell is held
    Dead,    // X eyes, frown
    Cool,    // sunglasses on win
}

/// Smiley face pixel art on a 17x17 grid inside the 26x26 button.
fn face_art(face: Face) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let quad = |dx: f32, dy: f32, w: f32, h: f32, color: Rgb, window: &mut Window| {
                window.paint_quad(fill(
                    Bounds::new(point(px(ox + dx), px(oy + dy)), size(px(w), px(h))),
                    color,
                ));
            };
            // Circle: rows of the 17px disc (outline black, fill yellow).
            let rows: [(f32, f32); 17] = [
                (5.0, 7.0),
                (3.0, 11.0),
                (2.0, 13.0),
                (1.0, 15.0),
                (1.0, 15.0),
                (0.0, 17.0),
                (0.0, 17.0),
                (0.0, 17.0),
                (0.0, 17.0),
                (0.0, 17.0),
                (0.0, 17.0),
                (0.0, 17.0),
                (1.0, 15.0),
                (1.0, 15.0),
                (2.0, 13.0),
                (3.0, 11.0),
                (5.0, 7.0),
            ];
            for (y, &(x, w)) in rows.iter().enumerate() {
                quad(x, y as f32, w, 1.0, BLACK, window);
                if y > 0 && y < 16 {
                    quad(x + 1.0, y as f32, w - 2.0, 1.0, FACE_YELLOW, window);
                }
            }
            match face {
                Face::Smile | Face::Pressed => {
                    quad(4.0, 5.0, 2.0, 3.0, BLACK, window);
                    quad(11.0, 5.0, 2.0, 3.0, BLACK, window);
                }
                Face::Dead => {
                    for (ex, ey) in [(4.0, 5.0), (11.0, 5.0)] {
                        for i in 0..3 {
                            quad(ex + i as f32, ey + i as f32, 1.0, 1.0, BLACK, window);
                            quad(ex + 2.0 - i as f32, ey + i as f32, 1.0, 1.0, BLACK, window);
                        }
                    }
                }
                Face::Cool => {
                    // Sunglasses: two black lenses + bridge + temples.
                    quad(1.0, 5.0, 15.0, 1.0, BLACK, window);
                    quad(2.0, 6.0, 5.0, 3.0, BLACK, window);
                    quad(10.0, 6.0, 5.0, 3.0, BLACK, window);
                    quad(3.0, 9.0, 3.0, 1.0, BLACK, window);
                    quad(11.0, 9.0, 3.0, 1.0, BLACK, window);
                }
            }
            match face {
                Face::Smile | Face::Cool => {
                    // Smile arc.
                    quad(4.0, 10.0, 1.0, 2.0, BLACK, window);
                    quad(12.0, 10.0, 1.0, 2.0, BLACK, window);
                    quad(5.0, 12.0, 2.0, 1.0, BLACK, window);
                    quad(10.0, 12.0, 2.0, 1.0, BLACK, window);
                    quad(7.0, 13.0, 3.0, 1.0, BLACK, window);
                }
                Face::Pressed => {
                    // "o" mouth: 3x3 ring.
                    quad(7.0, 11.0, 3.0, 3.0, BLACK, window);
                    quad(8.0, 12.0, 1.0, 1.0, FACE_YELLOW, window);
                }
                Face::Dead => {
                    // Frown arc (inverted smile).
                    quad(7.0, 11.0, 3.0, 1.0, BLACK, window);
                    quad(5.0, 12.0, 2.0, 1.0, BLACK, window);
                    quad(10.0, 12.0, 2.0, 1.0, BLACK, window);
                    quad(4.0, 13.0, 1.0, 2.0, BLACK, window);
                    quad(12.0, 13.0, 1.0, 2.0, BLACK, window);
                }
            }
        },
    )
    .w(px(17.0))
    .h(px(17.0))
    .flex_none()
}

/// Flag / mine / crossed-mine / question glyphs for a 16px cell.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Glyph {
    Flag,
    Mine,
    CrossedMine,
    Question,
}

fn cell_glyph(glyph: Glyph) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let quad = |dx: f32, dy: f32, w: f32, h: f32, color: Rgb, window: &mut Window| {
                window.paint_quad(fill(
                    Bounds::new(point(px(ox + dx), px(oy + dy)), size(px(w), px(h))),
                    color,
                ));
            };
            match glyph {
                Glyph::Flag => {
                    // Red pennant on a black pole with a base.
                    quad(7.0, 2.0, 1.0, 9.0, BLACK, window); // pole
                    quad(3.0, 2.0, 4.0, 1.0, FLAG_RED, window);
                    quad(3.0, 3.0, 5.0, 2.0, FLAG_RED, window);
                    quad(4.0, 5.0, 4.0, 1.0, FLAG_RED, window);
                    quad(5.0, 6.0, 3.0, 1.0, FLAG_RED, window);
                    quad(5.0, 11.0, 5.0, 1.0, BLACK, window); // base
                    quad(4.0, 12.0, 7.0, 2.0, BLACK, window);
                }
                Glyph::Mine | Glyph::CrossedMine => {
                    // Spiky ball with a white glint.
                    quad(7.0, 1.0, 2.0, 14.0, BLACK, window);
                    quad(1.0, 7.0, 14.0, 2.0, BLACK, window);
                    for i in 0..4 {
                        quad(3.0 + i as f32, 3.0 + i as f32, 2.0, 2.0, BLACK, window);
                        quad(11.0 - i as f32, 3.0 + i as f32, 2.0, 2.0, BLACK, window);
                        quad(3.0 + i as f32, 11.0 - i as f32, 2.0, 2.0, BLACK, window);
                        quad(11.0 - i as f32, 11.0 - i as f32, 2.0, 2.0, BLACK, window);
                    }
                    quad(5.0, 5.0, 6.0, 6.0, BLACK, window);
                    quad(6.0, 6.0, 2.0, 2.0, WHITE, window);
                    if glyph == Glyph::CrossedMine {
                        for i in 0..14 {
                            quad(1.0 + i as f32, 1.0 + i as f32, 2.0, 1.0, FLAG_RED, window);
                            quad(13.0 - i as f32, 1.0 + i as f32, 2.0, 1.0, FLAG_RED, window);
                        }
                    }
                }
                Glyph::Question => {
                    // "?" from pixel rows, black.
                    let rows = [
                        " XXX ", "X   X", "    X", "   X ", "  X  ", "  X  ", "     ", "  X  ",
                    ];
                    for (y, row) in rows.iter().enumerate() {
                        for (x, ch) in row.chars().enumerate() {
                            if ch == 'X' {
                                quad(5.0 + x as f32, 3.0 + y as f32, 1.0, 1.0, BLACK, window);
                            }
                        }
                    }
                }
            }
        },
    )
    .w(px(16.0))
    .h(px(16.0))
    .flex_none()
}

// ------------------------------------------------------------ view

struct Minesweeper {
    scheme: Scheme,
    game: Game,
    /// Buttons currently held: (left, right) for chord detection.
    held: (bool, bool),
    /// Cell where the current press started.
    press_cell: Option<usize>,
    show_about: bool,
}

const CELL: f32 = 16.0;
/// Window chrome around the board: frame 3+3, body padding, bevels.
fn window_size(level: Level) -> (f32, f32) {
    let board_w = level.cols() as f32 * CELL;
    let board_h = level.rows() as f32 * CELL;
    // frame(6) + body pad(12) + board bevel(6)
    let w = board_w + 24.0;
    // frame(6) + caption(18) + menu(18) + body pad(12) + header(37+6)
    // + gap(6) + board bevel(6) + board
    let h = board_h + 109.0;
    (w, h)
}

impl Minesweeper {
    fn new(level: Level) -> Self {
        let mut game = Game::new(level);
        if std::env::var_os("GPUI98_MINES_DEMO").is_some() {
            // Deterministic mid-game for captures: fixed seed, open a
            // corner area and flag two mines next to opened numbers.
            game.seed = 0x1234_5678_9abc_def1;
            let start = game.idx(1, 1);
            game.open(start);
            let mut flagged = 0;
            for i in 0..game.cells.len() {
                if flagged >= 2 {
                    break;
                }
                if game.cells[i].mine
                    && game
                        .neighbors(i)
                        .iter()
                        .any(|&n| game.cells[n].state == CellState::Open)
                {
                    game.cycle_flag(i);
                    flagged += 1;
                }
            }
            game.seconds = 42;
        }
        Self {
            scheme: Scheme::CLASSIC,
            game,
            held: (false, false),
            press_cell: None,
            show_about: false,
        }
    }

    fn set_level(&mut self, level: Level, window: &mut Window) {
        self.game.reset(level);
        self.held = (false, false);
        self.press_cell = None;
        let (w, h) = window_size(level);
        window.resize(size(px(w), px(h)));
    }

    fn press_preview(&mut self, cell: usize) {
        // While holding, covered cells under the pointer (and, for a
        // chord press, the covered neighbors) render pressed.
        let mut preview = Vec::new();
        if self.game.cells[cell].state == CellState::Open && self.held.0 && self.held.1 {
            for n in self.game.neighbors(cell) {
                if self.game.cells[n].state == CellState::Covered
                    || self.game.cells[n].state == CellState::Question
                {
                    preview.push(n);
                }
            }
        } else if self.game.cells[cell].state == CellState::Covered
            || self.game.cells[cell].state == CellState::Question
        {
            preview.push(cell);
        }
        self.game.pressed = preview;
        self.game.pressing = true;
    }

    fn on_down(&mut self, cell: usize, button: MouseButton) {
        if matches!(self.game.phase, Phase::Won | Phase::Lost) {
            return;
        }
        match button {
            MouseButton::Left => self.held.0 = true,
            MouseButton::Right => {
                self.held.1 = true;
                if !self.held.0 {
                    // Plain right-click flags immediately on press.
                    self.game.cycle_flag(cell);
                }
            }
            _ => return,
        }
        self.press_cell = Some(cell);
        self.press_preview(cell);
    }

    fn on_up(&mut self, cell: usize, button: MouseButton) {
        let was_both = self.held.0 && self.held.1;
        match button {
            MouseButton::Left => self.held.0 = false,
            MouseButton::Right => self.held.1 = false,
            _ => return,
        }
        self.game.pressed.clear();
        self.game.pressing = false;
        if was_both {
            // Chord fires when the first of the two buttons releases.
            self.game.chord(cell);
            self.press_cell = None;
            return;
        }
        if button == MouseButton::Left && self.press_cell == Some(cell) {
            self.game.open(cell);
        }
        if !self.held.0 && !self.held.1 {
            self.press_cell = None;
        }
    }
}

impl Render for Minesweeper {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = self.scheme;
        let weak: WeakEntity<Self> = cx.entity().downgrade();
        let level = self.game.level;

        let menus = vec![
            Menu::new(
                "ゲーム(&G)",
                vec![
                    MenuItem::new("new", "スタート(&N)\tF2"),
                    MenuItem::separator(),
                    MenuItem::new("beginner", "初級(&B)").checked(level == Level::Beginner),
                    MenuItem::new("intermediate", "中級(&I)").checked(level == Level::Intermediate),
                    MenuItem::new("expert", "上級(&E)").checked(level == Level::Expert),
                    MenuItem::separator(),
                    MenuItem::new("exit", "マインスイーパの終了(&X)"),
                ],
            ),
            Menu::new(
                "ヘルプ(&H)",
                vec![MenuItem::new("about", "バージョン情報(&A)")],
            ),
        ];
        let menu_bar = MenuBar::new("menubar", scheme).menus(menus).on_select({
            let weak = weak.clone();
            move |id, window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    match id.as_str() {
                        "new" => this.game.reset(this.game.level),
                        "beginner" => this.set_level(Level::Beginner, window),
                        "intermediate" => this.set_level(Level::Intermediate, window),
                        "expert" => this.set_level(Level::Expert, window),
                        "exit" => window.remove_window(),
                        "about" => this.show_about = true,
                        _ => {}
                    }
                    cx.notify();
                });
            }
        });

        let face = match self.game.phase {
            Phase::Won => Face::Cool,
            Phase::Lost => Face::Dead,
            _ if self.game.pressing => Face::Pressed,
            _ => Face::Smile,
        };
        let smile = div()
            .id("smile")
            .relative()
            .w(px(26.0))
            .h(px(26.0))
            .flex_none()
            .bg(scheme.control)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, {
                let weak = weak.clone();
                move |_, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.game.pressing = true;
                        cx.notify();
                    });
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let weak = weak.clone();
                move |_, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.game.reset(this.game.level);
                        cx.notify();
                    });
                }
            })
            .child(face_art(face))
            .child(bevel_overlay(
                if self.game.pressing && !matches!(self.game.phase, Phase::Won | Phase::Lost) {
                    BevelStyle::RaisedPressed
                } else {
                    BevelStyle::Raised
                },
                scheme,
            ));

        let header = div()
            .relative()
            .h(px(37.0))
            .flex_none()
            .bg(scheme.control)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(px(6.0))
            .child(led_counter(self.game.counter(), scheme))
            .child(smile)
            .child(led_counter(self.game.seconds.min(999) as i32, scheme))
            .child(bevel_overlay(BevelStyle::Sunken, scheme));

        // Board rows.
        let cols = level.cols();
        let rows = level.rows();
        let mut board_rows = Vec::with_capacity(rows);
        for y in 0..rows {
            let mut row_cells = Vec::with_capacity(cols);
            for x in 0..cols {
                let i = self.game.idx(x, y);
                let cell = self.game.cells[i];
                let pressed = self.game.pressed.contains(&i);
                let show_open = cell.state == CellState::Open || pressed;
                let mut cell_div = div()
                    .id(("cell", i))
                    .relative()
                    .w(px(CELL))
                    .h(px(CELL))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center();
                if show_open {
                    let bg = if self.game.exploded == Some(i) {
                        FLAG_RED
                    } else {
                        scheme.control
                    };
                    cell_div = cell_div.bg(bg);
                    // Open cells: 1px gray grid lines top/left.
                    cell_div = cell_div.child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let (ox, oy) =
                                    (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                                let gray = Rgb(0x808080);
                                window.paint_quad(fill(
                                    Bounds::new(point(px(ox), px(oy)), size(px(CELL), px(1.0))),
                                    gray,
                                ));
                                window.paint_quad(fill(
                                    Bounds::new(point(px(ox), px(oy)), size(px(1.0), px(CELL))),
                                    gray,
                                ));
                            },
                        )
                        .absolute()
                        .w(px(CELL))
                        .h(px(CELL)),
                    );
                    if cell.state == CellState::Open {
                        if cell.mine {
                            cell_div = cell_div.child(cell_glyph(Glyph::Mine));
                        } else if cell.around > 0 {
                            cell_div = cell_div.child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(gpui_98::kit::FontWeight::BOLD)
                                    .text_color(NUMBER_COLORS[cell.around as usize])
                                    .child(cell.around.to_string()),
                            );
                        }
                    }
                } else {
                    cell_div = cell_div.bg(scheme.control);
                    match cell.state {
                        CellState::Flagged => {
                            // On a loss, wrong flags show a crossed mine.
                            if self.game.phase == Phase::Lost && !cell.mine {
                                cell_div = cell_div.child(cell_glyph(Glyph::CrossedMine));
                            } else {
                                cell_div = cell_div.child(cell_glyph(Glyph::Flag));
                            }
                        }
                        CellState::Question => {
                            cell_div = cell_div.child(cell_glyph(Glyph::Question));
                        }
                        _ => {
                            if self.game.phase == Phase::Lost && cell.mine {
                                cell_div = cell_div.child(cell_glyph(Glyph::Mine));
                            }
                        }
                    }
                    cell_div = cell_div.child(bevel_overlay(BevelStyle::Raised, scheme));
                }
                let weak_down = weak.clone();
                let weak_up = weak.clone();
                let weak_move = weak.clone();
                cell_div = cell_div
                    .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, _, cx| {
                        let _ = weak_down.update(cx, |this, cx| {
                            this.on_down(i, MouseButton::Left);
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Right, {
                        let weak = weak.clone();
                        move |_: &MouseDownEvent, _, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.on_down(i, MouseButton::Right);
                                cx.notify();
                            });
                        }
                    })
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        let _ = weak_up.update(cx, |this, cx| {
                            this.on_up(i, MouseButton::Left);
                            cx.notify();
                        });
                    })
                    .on_mouse_up(MouseButton::Right, {
                        let weak = weak.clone();
                        move |_, _, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.on_up(i, MouseButton::Right);
                                cx.notify();
                            });
                        }
                    })
                    .on_mouse_move(move |event, _, cx| {
                        if event.pressed_button.is_some() {
                            let _ = weak_move.update(cx, |this, cx| {
                                if this.press_cell != Some(i) && (this.held.0 || this.held.1) {
                                    this.press_cell = Some(i);
                                    this.press_preview(i);
                                    cx.notify();
                                }
                            });
                        }
                    });
                row_cells.push(cell_div);
            }
            board_rows.push(div().flex().flex_row().children(row_cells));
        }
        let board = div()
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .children(board_rows)
            .child(bevel_overlay(BevelStyle::Sunken, scheme));

        // 1s timer while playing.
        let timer = Timer::new("mines-timer")
            .interval_ms(1000)
            .running(self.game.phase == Phase::Playing)
            .on_tick({
                let weak = weak.clone();
                move |_, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if this.game.phase == Phase::Playing && this.game.seconds < 999 {
                            this.game.seconds += 1;
                            cx.notify();
                        }
                    });
                }
            });

        let about = self.show_about.then(|| {
            div()
                .id("about-overlay")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    AboutDialog::new(
                        "about",
                        "マインスイーパ",
                        "gpui-98 サンプル",
                        "地雷を避けて、すべてのマスを開きましょう。",
                        scheme,
                    )
                    .on_ok({
                        let weak = weak.clone();
                        move |_, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.show_about = false;
                                cx.notify();
                            });
                        }
                    }),
                )
        });

        div()
            .relative()
            .child(
                ClassicWindow::new("マインスイーパ", scheme)
                    .icon(IconKind::Star)
                    .child(menu_bar)
                    .child(
                        div()
                            .bg(scheme.control)
                            .p(px(6.0))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(header)
                            .child(board),
                    )
                    .child(timer),
            )
            .children(about)
    }
}

fn main() {
    let level = match std::env::var("GPUI98_MINES_LEVEL").as_deref() {
        Ok("intermediate") => Level::Intermediate,
        Ok("expert") => Level::Expert,
        _ => Level::Beginner,
    };
    gpui_98::application().run(move |cx| {
        gpui_98::init(cx);
        let (w, h) = window_size(level);
        let bounds = Bounds::new(point(px(80.0), px(60.0)), size(px(w), px(h)));
        let options = gpui_98::kit::WindowOptions {
            window_bounds: Some(gpui_98::kit::WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui_98::kit::TitlebarOptions {
                title: Some("マインスイーパ".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            window_decorations: Some(gpui_98::kit::WindowDecorations::Client),
            app_owns_titlebar_drag: true,
            ..Default::default()
        };
        gpui_98::kit::open_window(options, cx, move |_, cx| {
            cx.new(|_| Minesweeper::new(level))
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_click_is_safe_and_opens_area() {
        let mut game = Game::new(Level::Beginner);
        game.seed = 42;
        let start = game.idx(0, 0);
        game.open(start);
        assert_eq!(game.phase, Phase::Playing);
        assert!(!game.cells[start].mine);
        for n in game.neighbors(start) {
            assert!(!game.cells[n].mine);
        }
        assert_eq!(
            game.cells.iter().filter(|c| c.mine).count(),
            Level::Beginner.mines()
        );
        assert!(game.opened > 1, "corner click should flood");
    }

    #[test]
    fn flag_cycle_and_counter() {
        let mut game = Game::new(Level::Beginner);
        game.cycle_flag(0);
        assert_eq!(game.counter(), 9);
        game.cycle_flag(0);
        assert_eq!(game.cells[0].state, CellState::Question);
        assert_eq!(game.counter(), 10);
        game.cycle_flag(0);
        assert_eq!(game.cells[0].state, CellState::Covered);
    }

    #[test]
    fn opening_a_mine_loses_and_chord_opens() {
        let mut game = Game::new(Level::Beginner);
        game.seed = 7;
        let start = game.idx(4, 4);
        game.open(start);
        let mine = game.cells.iter().position(|c| c.mine).unwrap();
        game.open(mine);
        assert_eq!(game.phase, Phase::Lost);
        assert_eq!(game.exploded, Some(mine));

        // Chord: flag every mine around an open number, then chord.
        let mut game = Game::new(Level::Intermediate);
        game.seed = 99;
        let start = game.idx(8, 8);
        game.open(start);
        let numbered = (0..game.cells.len())
            .find(|&i| game.cells[i].state == CellState::Open && game.cells[i].around > 0);
        if let Some(n) = numbered {
            for nb in game.neighbors(n) {
                if game.cells[nb].mine {
                    game.cycle_flag(nb);
                }
            }
            let before = game.opened;
            game.chord(n);
            assert!(game.opened >= before);
            assert_ne!(game.phase, Phase::Lost);
        }
    }

    #[test]
    fn opening_everything_wins() {
        let mut game = Game::new(Level::Beginner);
        game.seed = 1234;
        game.open(game.idx(0, 0));
        for i in 0..game.cells.len() {
            if !game.cells[i].mine && game.cells[i].state != CellState::Open {
                game.open(i);
            }
        }
        assert_eq!(game.phase, Phase::Won);
        assert_eq!(game.counter(), 0);
    }
}
