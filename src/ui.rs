//! Интерфейс: меню режимов, игровой цикл, команды, панель состояния.

use std::io::{self, BufRead, IsTerminal, Write};
use std::time::Duration;

use crate::board::{file_of, Color, PieceKind, Position, Sq};
use crate::book;
use crate::config::Settings;
use crate::engine::{format_score, Limits, Searcher};
use crate::eval::evaluate_white;
use crate::hash::hash_position;
use crate::moves::{generate_legal, make_move, Move};
use crate::pgn;
use crate::render::{self, RenderOptions};
use crate::rules::{in_check, insufficient_material};
use crate::san::{move_to_san, parse_move};
use crate::theme::{
    format_hex, parse_hex, BoardSize, HudLayout, Palette, PieceChoice, Rgb, ThemeName,
};

/// Режим партии.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Человек за `human_color` против ИИ.
    VsAi { human_color: Color },
    /// ИИ против ИИ.
    AiVsAi,
    /// Двое людей за одной доской.
    TwoHumans,
}

impl Mode {
    fn label(self) -> &'static str {
        match self {
            Mode::VsAi {
                human_color: Color::White,
            } => "человек (белые) против ИИ",
            Mode::VsAi {
                human_color: Color::Black,
            } => "человек (чёрные) против ИИ",
            Mode::AiVsAi => "ИИ против ИИ",
            Mode::TwoHumans => "двое за одной доской",
        }
    }

    /// Короткая подпись для HUD (влезает в 24 символа).
    fn short_label(self, unicode: bool) -> &'static str {
        match self {
            Mode::VsAi {
                human_color: Color::White,
            } => {
                if unicode {
                    "человек ♔"
                } else {
                    "человек W"
                }
            }
            Mode::VsAi {
                human_color: Color::Black,
            } => {
                if unicode {
                    "человек ♚"
                } else {
                    "человек B"
                }
            }
            Mode::AiVsAi => "ИИ vs ИИ",
            Mode::TwoHumans => "двое",
        }
    }
}

/// Партия: текущая позиция, история ходов и история позиций (для отката и повторов).
pub struct Game {
    pub start: Position,
    pub pos: Position,
    pub moves: Vec<Move>,
    pub positions: Vec<Position>,
    /// Цвет сдавшегося игрока, если партия закончилась сдачей.
    pub resigned: Option<Color>,
}

impl Game {
    pub fn new(start: Position) -> Game {
        Game {
            start: start.clone(),
            pos: start.clone(),
            moves: Vec::new(),
            positions: vec![start],
            resigned: None,
        }
    }

    /// Сделать ход.
    pub fn play(&mut self, mv: Move) {
        self.pos = make_move(&self.pos, &mv);
        self.moves.push(mv);
        self.positions.push(self.pos.clone());
    }

    /// Откатить последний ход.
    pub fn undo(&mut self) -> Option<Move> {
        let mv = self.moves.pop()?;
        self.positions.pop();
        self.pos = self.positions.last()?.clone();
        Some(mv)
    }

    /// SAN всех сделанных ходов.
    pub fn sans(&self) -> Vec<String> {
        let mut pos = self.start.clone();
        let mut out = Vec::with_capacity(self.moves.len());
        for mv in &self.moves {
            out.push(move_to_san(&pos, mv));
            pos = make_move(&pos, mv);
        }
        out
    }
}

/// Состояние партии.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Playing,
    Check,
    Checkmate(Color),
    Stalemate,
    DrawRepetition,
    DrawFifty,
    DrawMaterial,
    /// Сдача: победитель — указанный цвет.
    Resigned(Color),
}

impl Status {
    /// Человекочитаемый текст.
    pub fn text(self) -> String {
        match self {
            Status::Playing => "партия продолжается".to_string(),
            Status::Check => "шах!".to_string(),
            Status::Checkmate(winner) => format!("мат! победили {}", winner.name()),
            Status::Stalemate => "пат — ничья".to_string(),
            Status::DrawRepetition => "ничья: троекратное повторение".to_string(),
            Status::DrawFifty => "ничья: правило 50 ходов".to_string(),
            Status::DrawMaterial => "ничья: недостаточно материала".to_string(),
            Status::Resigned(winner) => format!(
                "{} сдался, победили {}",
                winner.opposite().name(),
                winner.name()
            ),
        }
    }

    /// Партия окончена?
    pub fn is_over(self) -> bool {
        !matches!(self, Status::Playing | Status::Check)
    }

    /// Результат партии в нотации PGN.
    pub fn result(self) -> &'static str {
        match self {
            Status::Checkmate(Color::White) | Status::Resigned(Color::White) => "1-0",
            Status::Checkmate(Color::Black) | Status::Resigned(Color::Black) => "0-1",
            Status::Stalemate
            | Status::DrawRepetition
            | Status::DrawFifty
            | Status::DrawMaterial => "1/2-1/2",
            _ => "*",
        }
    }
}

/// Определить состояние партии.
pub fn status(game: &Game) -> Status {
    if let Some(loser) = game.resigned {
        return Status::Resigned(loser.opposite());
    }
    if generate_legal(&game.pos).is_empty() {
        return if in_check(&game.pos, game.pos.turn) {
            Status::Checkmate(game.pos.turn.opposite())
        } else {
            Status::Stalemate
        };
    }
    if game.pos.halfmove >= 100 {
        return Status::DrawFifty;
    }
    if insufficient_material(&game.pos) {
        return Status::DrawMaterial;
    }
    let key = hash_position(&game.pos);
    let repeats = game
        .positions
        .iter()
        .filter(|p| hash_position(p) == key)
        .count();
    if repeats >= 3 {
        return Status::DrawRepetition;
    }
    if in_check(&game.pos, game.pos.turn) {
        Status::Check
    } else {
        Status::Playing
    }
}

/// Материальный счёт: разница белых и чёрных в пешках.
pub fn material_balance(game: &Game) -> i32 {
    let mut w = 0;
    let mut b = 0;
    for (_, p) in game.pos.pieces() {
        let v = p.kind.value();
        if p.color == Color::White {
            w += v;
        } else {
            b += v;
        }
    }
    (w - b) / 100
}

/// Ход ИИ: сначала книга, потом минимакс.
fn ai_move(game: &Game, level: u8, ai_color: Color) -> Option<(Move, String)> {
    let sans = game.sans();
    if let Some(bm) = book::book_move(&sans, &game.pos, ai_color) {
        if let Ok(mv) = parse_move(&game.pos, bm.san) {
            let last = sans.last().cloned().unwrap_or_else(|| "—".to_string());
            return Some((mv, format!("книга: IF {last} → {} ({})", bm.san, bm.reason)));
        }
    }
    let limits = match level {
        1 => Limits::new(1, 1_500),
        2 => Limits::new(2, 3_000),
        _ => Limits::new(6, 6_000),
    };
    let mut searcher = Searcher::new();
    let res = searcher.search(&game.pos, limits);
    res.best
        .map(|mv| (mv, format!("{} ({} узлов)", res.reason, res.nodes)))
}

// --- HUD: панель справа от доски -----------------------------------------

const PANEL_W: usize = 28;

fn ansi_fg(c: Rgb) -> String {
    format!("\x1b[38;2;{};{};{}m", c.0, c.1, c.2)
}

fn ansi_bg(c: Rgb) -> String {
    format!("\x1b[48;2;{};{};{}m", c.0, c.1, c.2)
}

fn swatch(rgb: Rgb, opts: &RenderOptions) -> String {
    if opts.color {
        format!("{}   \x1b[0m", ansi_bg(rgb))
    } else {
        String::new()
    }
}

/// Верхняя/нижняя граница панели.
fn panel_border_line(
    opts: &RenderOptions,
    left: &str,
    fill: &str,
    right: &str,
    color: Rgb,
) -> String {
    let mut out = String::new();
    if opts.color {
        out.push_str(&ansi_bg(opts.palette.panel_bg));
        out.push_str(&ansi_fg(color));
    }
    out.push_str(left);
    out.push_str(&fill.repeat(PANEL_W - 2));
    out.push_str(right);
    if opts.color {
        out.push_str("\x1b[0m");
    }
    out
}

/// Верхняя граница с заголовком HUD: ровно 28 колонок.
fn panel_header(opts: &RenderOptions) -> String {
    let p = &opts.palette;
    let (left, title, rest, right, fill, fill_n) = if opts.unicode {
        ("╔═ ", "◢ HUD", "// 2077", "╗", '═', PANEL_W - 18)
    } else {
        ("+- ", "HUD", "// 2077", "+", '-', PANEL_W - 16)
    };
    let mut out = String::new();
    if opts.color {
        out.push_str(&ansi_bg(p.panel_bg));
        out.push_str(&ansi_fg(p.panel_border));
    }
    out.push_str(left);
    out.push_str(title);
    if opts.color {
        out.push_str(&ansi_fg(p.panel_accent));
    }
    out.push(' ');
    out.push_str(rest);
    if opts.color {
        out.push_str(&ansi_fg(p.panel_border));
    }
    out.push(' ');
    out.push_str(&fill.to_string().repeat(fill_n));
    out.push_str(right);
    if opts.color {
        out.push_str("\x1b[0m");
    }
    out
}

fn panel_sep(opts: &RenderOptions) -> String {
    if opts.unicode {
        panel_border_line(opts, "╠", "═", "╣", opts.palette.panel_accent)
    } else {
        panel_border_line(opts, "+", "-", "+", opts.palette.panel_accent)
    }
}

fn panel_bottom(opts: &RenderOptions) -> String {
    if opts.unicode {
        panel_border_line(opts, "╚", "═", "╝", opts.palette.panel_border)
    } else {
        panel_border_line(opts, "+", "-", "+", opts.palette.panel_border)
    }
}

/// Строка панели: части текста с необязательным цветом, ровно 28 колонок.
fn panel_row<S: AsRef<str>>(parts: &[(S, Option<Rgb>)], opts: &RenderOptions) -> String {
    let p = &opts.palette;
    let max = PANEL_W - 4;
    let mut body = String::new();
    let mut used = 0;
    for (text, color) in parts {
        if used >= max {
            break;
        }
        let take: String = text.as_ref().chars().take(max - used).collect();
        used += take.chars().count();
        if opts.color {
            if let Some(c) = color {
                body.push_str(&ansi_fg(*c));
            }
        }
        body.push_str(&take);
    }
    let pad = max - used;
    let bar = if opts.unicode { "║" } else { "|" };
    let mut out = String::new();
    if opts.color {
        out.push_str(&ansi_bg(p.panel_bg));
        out.push_str(&ansi_fg(p.panel_border));
    }
    out.push_str(bar);
    out.push(' ');
    out.push_str(&body);
    out.push_str(&" ".repeat(pad));
    out.push(' ');
    if opts.color {
        out.push_str(&ansi_fg(p.panel_border));
    }
    out.push_str(bar);
    if opts.color {
        out.push_str("\x1b[0m");
    }
    out
}

fn panel_blank(opts: &RenderOptions) -> String {
    panel_row::<&str>(&[], opts)
}

/// Десять блоков шкалы: цвет оценки, яркость растёт слева направо.
/// `solid` фиксирует цвет для итога партии.
fn eval_bar(
    fill: usize,
    solid: Option<Rgb>,
    base: Rgb,
    opts: &RenderOptions,
) -> Vec<(String, Option<Rgb>)> {
    let full = if opts.unicode { "█" } else { "#" };
    let empty = if opts.unicode { "░" } else { "-" };
    (0..10)
        .map(|i| {
            if i < fill {
                let color = solid.unwrap_or_else(|| {
                    let t = if fill == 0 {
                        0.0
                    } else {
                        (i + 1) as f32 / fill as f32
                    };
                    render::blend(opts.palette.hud_dim, base, (35.0 + 65.0 * t) as u16)
                });
                (full.to_string(), Some(color))
            } else {
                (empty.to_string(), Some(opts.palette.hud_dim))
            }
        })
        .collect()
}

/// Недостающие фигуры: (захвачены белыми, захвачены чёрными).
pub fn captured_pieces(game: &Game) -> (Vec<PieceKind>, Vec<PieceKind>) {
    let mut by_white = Vec::new();
    let mut by_black = Vec::new();
    for (i, mv) in game.moves.iter().enumerate() {
        let before = &game.positions[i];
        let Some(moving) = before.squares[mv.from as usize] else {
            continue;
        };
        let captured = if let Some(p) = before.squares[mv.to as usize] {
            Some((p.kind, p.color))
        } else if moving.kind == PieceKind::Pawn && file_of(mv.from) != file_of(mv.to) {
            // Взятие на проходе: пешка стоит не на поле назначения.
            Some((PieceKind::Pawn, moving.color.opposite()))
        } else {
            None
        };
        if let Some((kind, color)) = captured {
            if color == Color::White {
                by_black.push(kind);
            } else {
                by_white.push(kind);
            }
        }
    }
    let value = |kind: PieceKind| match kind {
        PieceKind::Queen => 0,
        PieceKind::Rook => 1,
        PieceKind::Bishop => 2,
        PieceKind::Knight => 3,
        PieceKind::Pawn => 4,
        PieceKind::King => 5,
    };
    by_white.sort_by_key(|kind| value(*kind));
    by_black.sort_by_key(|kind| value(*kind));
    (by_white, by_black)
}

fn trophy_glyphs(pieces: &[PieceKind], color: Color, opts: &RenderOptions) -> String {
    if pieces.is_empty() {
        return "—".to_string();
    }
    let mut out: String = pieces
        .iter()
        .take(10)
        .map(|kind| render::piece_glyph(*kind, color, opts.unicode, opts.piece_style()))
        .collect();
    if pieces.len() > 10 {
        out.push('…');
    }
    out
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Правая панель: ровно `opts.size.board_h()` строк.
fn hud_lines(game: &Game, opts: &RenderOptions, mode: Mode, level: u8) -> Vec<String> {
    let p = &opts.palette;
    let st = status(game);
    let eval = evaluate_white(&game.pos);
    let balance = material_balance(game);
    let (by_white, by_black) = captured_pieces(game);
    let sans = game.sans();
    let full = opts.size.board_h() >= 26;
    let mut rows = Vec::with_capacity(opts.size.board_h());

    rows.push(panel_header(opts));

    let turn_name = if game.pos.turn == Color::White {
        "БЕЛЫЕ"
    } else {
        "ЧЁРНЫЕ"
    };
    let turn_color = if game.pos.turn == Color::White {
        p.hud_white
    } else {
        p.hud_black
    };
    let mut turn_parts: Vec<(&str, Option<Rgb>)> =
        vec![("● ", Some(turn_color)), (turn_name, Some(turn_color))];
    if st == Status::Check {
        turn_parts.push((" · ШАХ", Some(p.hud_red)));
    }
    rows.push(panel_row(&turn_parts, opts));

    let last_text = sans.last().map(String::as_str).unwrap_or("—");
    let last_row = format!("последний  {last_text}");
    rows.push(panel_row(&[(last_row.as_str(), Some(p.hud_text))], opts));

    let (eval_label, eval_text, eval_color, fill, solid) = match st {
        Status::Checkmate(winner) | Status::Resigned(winner) => (
            "итог ",
            if winner == Color::White { "1-0" } else { "0-1" }.to_string(),
            if winner == Color::White {
                p.hud_green
            } else {
                p.hud_red
            },
            10,
            Some(if winner == Color::White {
                p.hud_green
            } else {
                p.hud_red
            }),
        ),
        Status::Stalemate | Status::DrawRepetition | Status::DrawFifty | Status::DrawMaterial => {
            ("итог ", "½-½".to_string(), p.hud_dim, 5, Some(p.hud_dim))
        }
        _ => (
            "оценка ",
            format!("{:+.2}", eval as f64 / 100.0),
            if eval >= 0 { p.hud_green } else { p.hud_red },
            (((eval.clamp(-500, 500) + 500) / 100) as usize).min(10),
            None,
        ),
    };
    let blocks = eval_bar(fill, solid, eval_color, opts);
    if full {
        rows.push(panel_row(
            &[
                (eval_label, Some(p.hud_dim)),
                (eval_text.as_str(), Some(eval_color)),
            ],
            opts,
        ));
        let mut bar_parts: Vec<(&str, Option<Rgb>)> = vec![("  ", None)];
        for (block, color) in &blocks {
            bar_parts.push((block.as_str(), *color));
        }
        rows.push(panel_row(&bar_parts, opts));
    } else {
        let mut parts: Vec<(&str, Option<Rgb>)> = vec![
            (eval_label, Some(p.hud_dim)),
            (eval_text.as_str(), Some(eval_color)),
            (" ", Some(p.hud_dim)),
        ];
        for (block, color) in &blocks {
            parts.push((block.as_str(), *color));
        }
        rows.push(panel_row(&parts, opts));
    }

    let balance_text = format!("{:+}", balance);
    let balance_color = if balance > 0 {
        p.hud_green
    } else if balance < 0 {
        p.hud_red
    } else {
        p.hud_dim
    };
    let material = format!("материал {}  ·  ход #{}", balance_text, game.pos.fullmove);
    rows.push(panel_row(&[(material.as_str(), Some(balance_color))], opts));

    rows.push(panel_sep(opts));
    rows.push(panel_row(&[("ТРОФЕИ", Some(p.hud_dim))], opts));
    let white_trophies = trophy_glyphs(&by_white, Color::Black, opts);
    let black_trophies = trophy_glyphs(&by_black, Color::White, opts);
    rows.push(panel_row(
        &[
            ("белые: ", Some(p.hud_dim)),
            (white_trophies.as_str(), Some(p.hud_black)),
        ],
        opts,
    ));
    rows.push(panel_row(
        &[
            ("чёрные: ", Some(p.hud_dim)),
            (black_trophies.as_str(), Some(p.hud_white)),
        ],
        opts,
    ));

    rows.push(panel_sep(opts));
    rows.push(panel_row(&[("ХОДЫ", Some(p.hud_dim))], opts));
    let move_rows = if full { 8 } else { 4 };
    let chunks: Vec<&[String]> = sans.chunks(2).collect();
    let first = chunks.len().saturating_sub(move_rows);
    let mut shown = 0;
    if chunks.is_empty() {
        rows.push(panel_row(&[("—", Some(p.hud_dim))], opts));
        shown = 1;
    }
    for (i, chunk) in chunks.iter().enumerate().skip(first) {
        let text = if chunk.len() == 2 {
            format!("{}. {} {}", i + 1, chunk[0], chunk[1])
        } else {
            format!("{}. {}", i + 1, chunk[0])
        };
        let color = if i + 1 == chunks.len() {
            p.hud_green
        } else {
            p.hud_text
        };
        rows.push(panel_row(&[(text.as_str(), Some(color))], opts));
        shown += 1;
    }
    for _ in shown..move_rows {
        rows.push(panel_blank(opts));
    }

    rows.push(panel_sep(opts));
    let mode_text = format!("режим  {} · ур. {}", mode.short_label(opts.unicode), level);
    rows.push(panel_row(&[(mode_text.as_str(), Some(p.hud_text))], opts));

    if full {
        let theme_text = format!("тема  {} · {}", opts.theme.label(), opts.size.label());
        rows.push(panel_row(&[(theme_text.as_str(), Some(p.hud_dim))], opts));
        let look_text = format!("фигуры {}", opts.pieces_label());
        rows.push(panel_row(&[(look_text.as_str(), Some(p.hud_dim))], opts));
        let hud_text = format!("hud {} · settings", opts.hud.label());
        rows.push(panel_row(&[(hud_text.as_str(), Some(p.hud_dim))], opts));
    }

    rows.push(panel_bottom(opts));
    debug_assert_eq!(rows.len(), opts.size.board_h());
    rows
}

fn footer_line(game: &Game, opts: &RenderOptions, notice: Option<&str>) -> String {
    let st = status(game);
    let (text, color) = if let Some(note) = notice {
        let color = if note.starts_with("Не ")
            || note.starts_with("Нет ")
            || note.contains("не удалось")
            || note.contains("не ваша")
            || note.contains("не нашёл")
            || note.contains("нечего")
            || note.contains("Пустая")
            || note.contains("Ошибка")
            || note.contains("должен")
        {
            opts.palette.hud_red
        } else {
            opts.palette.hud_green
        };
        (note.to_string(), color)
    } else if st.is_over() {
        (st.text(), opts.palette.panel_accent)
    } else {
        (
            format!(
                "ход #{} · материал {:+} · оценка {:+.2}",
                game.pos.fullmove,
                material_balance(game),
                evaluate_white(&game.pos) as f64 / 100.0
            ),
            opts.palette.hud_dim,
        )
    };
    let text = truncate_chars(&text, 74);
    let prefix = if opts.unicode { "  ▸ " } else { "  > " };
    if opts.color {
        format!("{prefix}{}{}\x1b[0m", ansi_fg(color), text)
    } else {
        format!("{prefix}{text}")
    }
}

fn controls_line(opts: &RenderOptions) -> String {
    let text = "  [h]elp  [m]oves  [u]ndo  [f]lip  [s]ettings  [q]uit";
    if opts.color {
        format!("{}{}\x1b[0m", ansi_fg(opts.palette.hud_dim), text)
    } else {
        text.to_string()
    }
}

// --- HUD снизу: горизонтальный дашборд -----------------------------------

const BELOW_W: usize = 76;
const TAGLINE: &str = "  ·  терминальные шахматы";

fn hbar_border(opts: &RenderOptions, left: &str, fill: char, right: &str, color: Rgb) -> String {
    let mut out = String::new();
    if opts.color {
        out.push_str(&ansi_bg(opts.palette.panel_bg));
        out.push_str(&ansi_fg(color));
    }
    out.push_str(left);
    out.push_str(&fill.to_string().repeat(BELOW_W - 2));
    out.push_str(right);
    if opts.color {
        out.push_str("\x1b[0m");
    }
    out
}

fn hbar_top(opts: &RenderOptions) -> String {
    let p = &opts.palette;
    let (left, label, right, fill) = if opts.unicode {
        ("╔═ ", "HUD // 2077 ", "╗", '═')
    } else {
        ("+- ", "HUD // 2077 ", "+", '-')
    };
    let count = BELOW_W - left.chars().count() - label.chars().count() - right.chars().count();
    let mut out = String::new();
    if opts.color {
        out.push_str(&ansi_bg(p.panel_bg));
        out.push_str(&ansi_fg(p.panel_border));
    }
    out.push_str(left);
    if opts.color {
        out.push_str(&ansi_fg(p.panel_accent));
    }
    out.push_str(label);
    if opts.color {
        out.push_str(&ansi_fg(p.panel_border));
    }
    out.push_str(&fill.to_string().repeat(count));
    out.push_str(right);
    if opts.color {
        out.push_str("\x1b[0m");
    }
    out
}

fn hbar_bottom(opts: &RenderOptions) -> String {
    if opts.unicode {
        hbar_border(opts, "╚", '═', "╝", opts.palette.panel_border)
    } else {
        hbar_border(opts, "+", '-', "+", opts.palette.panel_border)
    }
}

fn hbar_row<S: AsRef<str>>(parts: &[(S, Option<Rgb>)], opts: &RenderOptions) -> String {
    let p = &opts.palette;
    let max = BELOW_W - 4;
    let mut body = String::new();
    let mut used = 0;
    for (text, color) in parts {
        if used >= max {
            break;
        }
        let take: String = text.as_ref().chars().take(max - used).collect();
        used += take.chars().count();
        if opts.color {
            if let Some(c) = color {
                body.push_str(&ansi_fg(*c));
            }
        }
        body.push_str(&take);
    }
    let pad = max - used;
    let bar = if opts.unicode { "║" } else { "|" };
    let mut out = String::new();
    if opts.color {
        out.push_str(&ansi_bg(p.panel_bg));
        out.push_str(&ansi_fg(p.panel_border));
    }
    out.push_str(bar);
    out.push(' ');
    out.push_str(&body);
    out.push_str(&" ".repeat(pad));
    out.push(' ');
    if opts.color {
        out.push_str(&ansi_fg(p.panel_border));
    }
    out.push_str(bar);
    if opts.color {
        out.push_str("\x1b[0m");
    }
    out
}

/// Горизонтальный дашборд под доской: 5 строк.
fn hud_below(game: &Game, opts: &RenderOptions, mode: Mode, level: u8) -> Vec<String> {
    let p = &opts.palette;
    let st = status(game);
    let balance = material_balance(game);
    let (by_white, by_black) = captured_pieces(game);
    let sans = game.sans();
    let eval = evaluate_white(&game.pos);

    let turn_name = if game.pos.turn == Color::White {
        "БЕЛЫЕ"
    } else {
        "ЧЁРНЫЕ"
    };
    let turn_color = if game.pos.turn == Color::White {
        p.hud_white
    } else {
        p.hud_black
    };
    let last_text = sans.last().map(String::as_str).unwrap_or("—");
    let (eval_label, eval_text, eval_color, fill, solid) = match st {
        Status::Checkmate(winner) | Status::Resigned(winner) => (
            "итог ",
            if winner == Color::White { "1-0" } else { "0-1" }.to_string(),
            if winner == Color::White {
                p.hud_green
            } else {
                p.hud_red
            },
            10,
            Some(if winner == Color::White {
                p.hud_green
            } else {
                p.hud_red
            }),
        ),
        Status::Stalemate | Status::DrawRepetition | Status::DrawFifty | Status::DrawMaterial => {
            ("итог ", "½-½".to_string(), p.hud_dim, 5, Some(p.hud_dim))
        }
        _ => (
            "оценка ",
            format!("{:+.2}", eval as f64 / 100.0),
            if eval >= 0 { p.hud_green } else { p.hud_red },
            (((eval.clamp(-500, 500) + 500) / 100) as usize).min(10),
            None,
        ),
    };

    let mut status_parts: Vec<(&str, Option<Rgb>)> = vec![
        ("● ", Some(turn_color)),
        (turn_name, Some(turn_color)),
        ("  ·  последний ", Some(p.hud_dim)),
        (last_text, Some(p.hud_text)),
        ("  ·  ", Some(p.hud_dim)),
        (eval_label, Some(p.hud_dim)),
        (eval_text.as_str(), Some(eval_color)),
        ("  ", Some(p.hud_dim)),
    ];
    let blocks = eval_bar(fill, solid, eval_color, opts);
    for (block, color) in &blocks {
        status_parts.push((block.as_str(), *color));
    }

    let white_trophies = trophy_glyphs(&by_white, Color::Black, opts);
    let black_trophies = trophy_glyphs(&by_black, Color::White, opts);
    let trophies = format!("ТРОФЕИ  белые: {white_trophies}   чёрные: {black_trophies}");
    let info = format!(
        "материал {:+}  ·  режим {} · ур. {}",
        balance,
        mode.short_label(opts.unicode),
        level
    );
    let move_text = {
        let chunks: Vec<&[String]> = sans.chunks(2).collect();
        let first = chunks.len().saturating_sub(4);
        let text = chunks
            .iter()
            .enumerate()
            .skip(first)
            .map(|(i, chunk)| {
                if chunk.len() == 2 {
                    format!("{}. {} {}", i + 1, chunk[0], chunk[1])
                } else {
                    format!("{}. {}", i + 1, chunk[0])
                }
            })
            .collect::<Vec<_>>()
            .join("   ");
        if text.is_empty() {
            "ХОДЫ  —".to_string()
        } else {
            format!("ХОДЫ  {text}")
        }
    };

    vec![
        hbar_top(opts),
        hbar_row(&status_parts, opts),
        hbar_row(
            &[
                (trophies.as_str(), Some(p.hud_text)),
                ("   ", Some(p.hud_dim)),
                (info.as_str(), Some(p.hud_dim)),
            ],
            opts,
        ),
        hbar_row(&[(move_text.as_str(), Some(p.hud_text))], opts),
        hbar_bottom(opts),
    ]
}

fn tagline(opts: &RenderOptions) -> String {
    if opts.color {
        format!("{}{}\x1b[0m", ansi_fg(opts.palette.hud_dim), TAGLINE)
    } else {
        TAGLINE.to_string()
    }
}

fn prompt_pad(opts: &RenderOptions) -> usize {
    if matches!(opts.hud, HudLayout::Below | HudLayout::None) {
        (BELOW_W.saturating_sub(12)) / 2
    } else {
        0
    }
}

fn centered_line(visible: usize, text: &str) -> String {
    format!(
        "{}{}",
        " ".repeat(BELOW_W.saturating_sub(visible) / 2),
        text
    )
}

/// Ширина строки без ANSI-последовательностей.
fn visible_width(text: &str) -> usize {
    let mut width = 0;
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            for ch in chars.by_ref() {
                if ch == 'm' {
                    break;
                }
            }
        } else {
            width += 1;
        }
    }
    width
}

/// Полный экран: заголовок, доска, HUD и нижняя строка.
pub fn render_state(
    game: &Game,
    opts: &RenderOptions,
    mode: Mode,
    level: u8,
    selected: Option<Sq>,
    targets: &[Sq],
    notice: Option<&str>,
) -> String {
    let board = render::board_lines(&game.pos, opts, game.moves.last(), selected, targets);
    let mut out = String::new();

    match opts.hud {
        HudLayout::Right => {
            let hud = hud_lines(game, opts, mode, level);
            debug_assert_eq!(board.len(), hud.len());
            out.push(' ');
            out.push_str(&render::title_line(opts));
            out.push_str(&tagline(opts));
            out.push('\n');
            for (b, h) in board.iter().zip(hud.iter()) {
                out.push(' ');
                out.push_str(b);
                out.push_str("  ");
                out.push_str(h);
                out.push('\n');
            }
        }
        HudLayout::Below | HudLayout::None => {
            let pad = BELOW_W.saturating_sub(render::board_width(opts)) / 2;
            out.push_str(&centered_line(
                render::board_width(opts),
                &render::title_line(opts),
            ));
            out.push('\n');
            out.push_str(&centered_line(TAGLINE.chars().count(), &tagline(opts)));
            out.push('\n');
            for b in &board {
                out.push_str(&" ".repeat(pad));
                out.push_str(b);
                out.push('\n');
            }
            if opts.hud == HudLayout::Below {
                for line in hud_below(game, opts, mode, level) {
                    out.push_str(&line);
                    out.push('\n');
                }
            }
        }
    }

    let footer = footer_line(game, opts, notice);
    let controls = controls_line(opts);
    if matches!(opts.hud, HudLayout::Below | HudLayout::None) {
        out.push_str(&centered_line(visible_width(&footer), &footer));
        out.push('\n');
        out.push_str(&centered_line(visible_width(&controls), &controls));
    } else {
        out.push_str(&footer);
        out.push('\n');
        out.push_str(&controls);
    }
    out.push('\n');
    out
}

fn print_state(
    game: &Game,
    opts: &RenderOptions,
    mode: Mode,
    level: u8,
    selected: Option<Sq>,
    targets: &[Sq],
    notice: Option<&str>,
) {
    print!(
        "{}",
        render_state(game, opts, mode, level, selected, targets, notice)
    );
    let _ = io::stdout().flush();
}

fn themes_text(opts: &RenderOptions) -> String {
    let mut out = String::from("ТЕМЫ:\n");
    for theme in ThemeName::ALL {
        let mark = if theme == opts.theme { '●' } else { ' ' };
        let mut line = format!("  {mark} {:<8}  ", theme.label());
        if opts.color {
            for rgb in theme.swatches() {
                line.push_str(&swatch(rgb, opts));
                line.push(' ');
            }
        }
        line.push_str(theme.description());
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("  theme <имя> — переключить");
    out
}

fn sizes_text(opts: &RenderOptions) -> String {
    let mut out = String::from("РАЗМЕР ПОЛЯ:\n");
    for size in BoardSize::ALL {
        let mark = if size == opts.size { '●' } else { ' ' };
        out.push_str(&format!(
            "  {mark} {:<8}  {:<20} доска {}×{}\n",
            size.label(),
            size.description(),
            size.board_w() + 8,
            size.board_h()
        ));
    }
    out.push_str("  size <имя> — переключить");
    out
}

fn pieces_text(opts: &RenderOptions) -> String {
    let mut out = String::from("ФИГУРЫ:\n");
    for pieces in PieceChoice::ALL {
        let mark = if pieces == opts.pieces { '●' } else { ' ' };
        out.push_str(&format!(
            "  {mark} {:<8}  {}\n",
            pieces.label(),
            pieces.description()
        ));
    }
    out.push_str(&format!("  сейчас: {}\n", opts.pieces_label()));
    out.push_str("  pieces <имя> — переключить");
    out
}

fn huds_text(opts: &RenderOptions) -> String {
    let mut out = String::from("HUD:\n");
    for hud in HudLayout::ALL {
        let mark = if hud == opts.hud { '●' } else { ' ' };
        out.push_str(&format!(
            "  {mark} {:<8}  {}\n",
            hud.label(),
            hud.description()
        ));
    }
    out.push_str("  hud <имя> — переключить");
    out
}

fn settings_text(settings: &Settings, opts: &RenderOptions) -> String {
    let mut out = String::from("НАСТРОЙКИ\n");
    out.push_str(&format!(
        "  тема      {}  — {}\n",
        opts.theme.label(),
        opts.theme.description()
    ));
    out.push_str(&format!(
        "  поле      {}  — {}, доска {}×{}\n",
        opts.size.label(),
        opts.size.cells_label(),
        opts.size.board_w() + 8,
        opts.size.board_h()
    ));
    out.push_str(&format!(
        "  фигуры    {}  — {}\n",
        opts.pieces_label(),
        opts.pieces.description()
    ));
    out.push_str(&format!(
        "  hud       {}  — {}\n",
        opts.hud.label(),
        opts.hud.description()
    ));
    out.push_str(&format!(
        "  ansi      {}  — {}\n",
        if opts.color { "вкл" } else { "выкл" },
        if opts.color {
            "цветная палитра"
        } else {
            "без цветов"
        }
    ));
    out.push_str(&format!(
        "  unicode   {}  — {}\n",
        if opts.unicode { "вкл" } else { "выкл" },
        if opts.unicode {
            "юникод-фигуры"
        } else {
            "ASCII-фигуры"
        }
    ));
    out.push_str(&format!(
        "  доска     {}  — {}\n",
        if opts.flip {
            "перевёрнута"
        } else {
            "обычная"
        },
        if opts.flip {
            "от чёрных"
        } else {
            "от белых"
        }
    ));
    out.push_str(&format!(
        "  цвета     {} + {} оверрайд(ов)\n",
        opts.theme.label(),
        settings.overrides.len()
    ));
    out.push_str(&format!("  конфиг    {}\n", settings.path.display()));
    out.push_str("\n  theme <имя> · size <имя> · pieces <имя> · hud <имя>\n");
    out.push_str("  color <ключ> <#hex> · colors · config save|reload|path");
    out
}

fn colors_text(settings: &Settings, opts: &RenderOptions) -> String {
    let mut out = format!(
        "ПАЛИТРА: {} — {}\n",
        opts.theme.label(),
        opts.theme.description()
    );
    for key in Palette::COLORS {
        let Some(rgb) = opts.palette.get(key) else {
            continue;
        };
        let mark = if settings.overrides.contains_key(key) {
            '*'
        } else {
            ' '
        };
        if opts.color {
            out.push_str(&format!(
                "  {mark} {:<14} {}  {}\n",
                key,
                format_hex(rgb),
                swatch(rgb, opts)
            ));
        } else {
            out.push_str(&format!("  {mark} {:<14} {}\n", key, format_hex(rgb)));
        }
    }
    out.push_str("  color <ключ> <#hex> · color reset");
    out
}

fn help_text() -> String {
    "\
Партия:
  help, ?, h       — эта справка
  board, b         — перерисовать доску
  moves, m         — список ходов
  legal [e2]       — легальные ходы (все или из клетки)
  undo, u          — откатить последний ход
  fen              — текущая позиция в FEN
  pgn              — партия в PGN
  save [файл]      — сохранить партию
  load <файл>      — загрузить партию
  level <1|2|3>    — сложность ИИ
  mode             — выбрать режим заново (новая партия)
  flip, f          — перевернуть доску
  resign           — сдаться
  new              — новая партия
  quit, q          — выход

Внешний вид:
  theme [имя]      — тема: cyber, classic, nord, matrix, amber, mono
  size [имя]       — поле: compact (3×2), normal (4×2), grand (5×3)
  pieces [имя]     — фигуры: auto, solid, classic, outline
  hud [имя]        — панель: right, below, none
  settings, s      — все текущие настройки
  colors           — палитра с hex-значениями
  color <ключ> <#hex> — свой цвет; color reset — вернуть тему
  config [save|reload|path] — конфиг ~/.config/chess/config

Ход вводится в шахматной нотации (e4, Nf3, exd5, O-O, e8=Q) или UCI (e2e4).
Можно нажать на клетку: e2 — покажет легальные ходы этой фигуры;
повторный ввод той же клетки снимает выбор."
        .to_string()
}

/// Основной игровой цикл.
pub fn run(settings: Settings, mut mode: Mode, mut level: u8, start: Position) -> io::Result<()> {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut game = Game::new(start);
    let mut settings = settings;
    let mut opts = settings.opts;
    let mut selected: Option<Sq> = None;
    let mut targets: Vec<Sq> = Vec::new();
    let tty = io::stdout().is_terminal();
    let mut notice: Option<String> = None;
    let mut no_clear = false;

    loop {
        // Стабильная перерисовка только в настоящем терминале. В пайпе
        // и в тестах экран не чистим, чтобы вывод оставался читаемым.
        if tty && !no_clear {
            print!("\x1b[2J\x1b[H");
        }
        no_clear = false;
        print_state(
            &game,
            &opts,
            mode,
            level,
            selected,
            &targets,
            notice.as_deref(),
        );
        notice = None;
        let st = status(&game);

        if st.is_over() {
            println!("  Введите new (новая партия), mode (сменить режим) или quit (выход).");
            let mut line = String::new();
            if input.read_line(&mut line)? == 0 {
                return Ok(());
            }
            if !tty {
                println!();
            }
            match line.trim().to_lowercase().as_str() {
                "new" | "n" => {
                    game = Game::new(game.start.clone());
                    selected = None;
                    targets.clear();
                    notice = Some("Новая партия.".to_string());
                }
                "mode" | "menu" | "режим" => {
                    if let Ok((m, l)) = choose_mode_from(&mut input, &opts, &game.start) {
                        mode = m;
                        level = l;
                    }
                    game = Game::new(game.start.clone());
                    selected = None;
                    targets.clear();
                    notice = Some(format!("Режим: {}, уровень {level}.", mode.label()));
                }
                "pgn" => {
                    println!("\n{}", pgn::to_pgn(&game.start, &game.moves, st.result()));
                    no_clear = true;
                }
                "quit" | "q" | "exit" | "выход" => return Ok(()),
                _ => {}
            }
            continue;
        }

        // Ход ИИ?
        let ai_color = match mode {
            Mode::VsAi { human_color } => human_color.opposite(),
            Mode::AiVsAi | Mode::TwoHumans => game.pos.turn,
        };
        let ai_turn = match mode {
            Mode::TwoHumans => false,
            Mode::AiVsAi => true,
            Mode::VsAi { human_color } => game.pos.turn != human_color,
        };

        if ai_turn {
            print!(
                "{}  ИИ ({}) думает... ",
                " ".repeat(prompt_pad(&opts)),
                ai_color.name()
            );
            let _ = io::stdout().flush();
            std::thread::sleep(Duration::from_millis(300));
            let result = ai_move(&game, level, ai_color);
            if tty {
                print!("\r\x1b[K");
                let _ = io::stdout().flush();
            } else {
                println!();
            }
            match result {
                Some((mv, reason)) => {
                    let san = move_to_san(&game.pos, &mv);
                    notice = Some(format!("ИИ ({}) играет {san} — {reason}", ai_color.name()));
                    game.play(mv);
                    selected = None;
                    targets.clear();
                    continue;
                }
                None => {
                    notice = Some("ИИ не нашёл хода.".to_string());
                    std::thread::sleep(Duration::from_millis(800));
                    continue;
                }
            }
        }

        // Ход человека.
        print!("{}  Ваш ход → ", " ".repeat(prompt_pad(&opts)));
        let _ = io::stdout().flush();
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(());
        }
        if !tty {
            println!();
        }
        let raw = line.trim().to_string();
        if raw.is_empty() {
            continue;
        }
        let mut parts = raw.split_whitespace();
        let cmd = parts.next().unwrap_or("").to_lowercase();
        let rest: Vec<&str> = parts.collect();
        let arg = rest.first().copied().unwrap_or("");
        let arg_lower = arg.to_lowercase();

        match cmd.as_str() {
            "help" | "?" | "h" | "помощь" => {
                println!("\n{}\n", help_text());
                no_clear = true;
            }
            "board" | "b" | "доска" => {}
            "moves" | "m" | "ходы" => {
                let sans = game.sans();
                if sans.is_empty() {
                    println!("  Ходов пока нет.");
                } else {
                    println!("  {}", sans.join(" "));
                }
                no_clear = true;
            }
            "legal" | "легальные" => {
                let moves = generate_legal(&game.pos);
                let square = render::parse_square(arg);
                if let Some(sq) = square {
                    if game.pos.squares[sq as usize].is_none() {
                        println!("  На {} нет фигуры.", render::square_name(sq));
                        no_clear = true;
                        continue;
                    }
                }
                let filtered: Vec<&Move> = match square {
                    Some(sq) => moves.iter().filter(|m| m.from == sq).collect(),
                    None => moves.iter().collect(),
                };
                if filtered.is_empty() {
                    println!("  Нет легальных ходов.");
                } else {
                    let list: Vec<String> =
                        filtered.iter().map(|m| move_to_san(&game.pos, m)).collect();
                    println!("  {}", list.join(", "));
                }
                no_clear = true;
            }
            "undo" | "u" | "откат" | "takeback" => {
                if let Some(mv) = game.undo() {
                    let san = move_to_san(game.positions.last().unwrap_or(&game.start), &mv);
                    notice = Some(format!("Откат хода {san}."));
                } else {
                    notice = Some("Откатывать нечего.".to_string());
                }
                selected = None;
                targets.clear();
            }
            "fen" => {
                println!("  {}", game.pos.to_fen());
                no_clear = true;
            }
            "pgn" => {
                println!(
                    "\n{}",
                    pgn::to_pgn(&game.start, &game.moves, status(&game).result())
                );
                no_clear = true;
            }
            "save" => {
                let path = if rest.is_empty() {
                    "chess.chesssave".to_string()
                } else {
                    rest.join(" ")
                };
                notice = Some(match save_game(&game, &path) {
                    Ok(()) => format!("Сохранено: {path}"),
                    Err(e) => format!("Не удалось сохранить: {e}"),
                });
            }
            "load" => {
                if rest.is_empty() {
                    notice = Some("Укажи файл: load <файл>".to_string());
                } else {
                    let path = rest.join(" ");
                    match load_game(&path) {
                        Ok(g) => {
                            game = g;
                            selected = None;
                            targets.clear();
                            notice = Some(format!("Загружено: {path}"));
                        }
                        Err(e) => notice = Some(format!("Не удалось загрузить: {e}")),
                    }
                }
            }
            "level" | "уровень" => match arg.parse::<u8>() {
                Ok(l) if (1..=3).contains(&l) => {
                    level = l;
                    notice = Some(format!("Уровень ИИ: {level}"));
                }
                _ => notice = Some("Уровень должен быть 1, 2 или 3.".to_string()),
            },
            "theme" | "тема" => {
                if arg.is_empty() {
                    println!("\n{}", themes_text(&opts));
                    no_clear = true;
                } else {
                    match ThemeName::from_name(arg) {
                        Some(theme) => {
                            settings.set_theme(theme);
                            opts = settings.opts;
                            notice = Some(format!(
                                "Тема: {} — {}.",
                                theme.label(),
                                theme.description()
                            ));
                        }
                        None => {
                            notice = Some(format!(
                                "Неизвестная тема «{arg}». Введите theme для списка."
                            ))
                        }
                    }
                }
            }
            "size" | "поле" => {
                if arg.is_empty() {
                    println!("\n{}", sizes_text(&opts));
                    no_clear = true;
                } else {
                    match BoardSize::from_name(arg) {
                        Some(size) => {
                            settings.set_size(size);
                            opts = settings.opts;
                            notice = Some(format!(
                                "Поле: {} — {}, доска {}×{}.",
                                size.label(),
                                size.cells_label(),
                                size.board_w() + 8,
                                size.board_h()
                            ));
                        }
                        None => {
                            notice = Some(format!(
                                "Неизвестный размер «{arg}». Введите size для списка."
                            ))
                        }
                    }
                }
            }
            "pieces" | "фигуры" => {
                if arg.is_empty() {
                    println!("\n{}", pieces_text(&opts));
                    no_clear = true;
                } else {
                    match PieceChoice::from_name(arg) {
                        Some(pieces) => {
                            settings.set_pieces(pieces);
                            opts = settings.opts;
                            notice = Some(format!(
                                "Фигуры: {} ({}) — сейчас {}.",
                                pieces.label(),
                                pieces.description(),
                                opts.pieces_label()
                            ));
                        }
                        None => {
                            notice = Some(format!(
                                "Неизвестный стиль «{arg}». Введите pieces для списка."
                            ))
                        }
                    }
                }
            }
            "hud" | "панель" => {
                if arg.is_empty() {
                    println!("\n{}", huds_text(&opts));
                    no_clear = true;
                } else {
                    match HudLayout::from_name(arg) {
                        Some(hud) => {
                            settings.set_hud(hud);
                            opts = settings.opts;
                            notice = Some(format!("HUD: {} — {}.", hud.label(), hud.description()));
                        }
                        None => {
                            notice = Some(format!(
                                "Неизвестная раскладка «{arg}». Введите hud для списка."
                            ))
                        }
                    }
                }
            }
            "settings" | "настройки" | "s" => {
                println!("\n{}", settings_text(&settings, &opts));
                no_clear = true;
            }
            "colors" | "цвета" => {
                println!("\n{}", colors_text(&settings, &opts));
                no_clear = true;
            }
            "color" | "цвет" => {
                if rest.is_empty() || arg_lower == "list" || arg_lower == "список" {
                    println!("\n{}", colors_text(&settings, &opts));
                    no_clear = true;
                } else if arg_lower == "reset" || arg_lower == "сброс" {
                    settings.reset_colors();
                    opts = settings.opts;
                    notice = Some("Цвета сброшены к палитре темы.".to_string());
                } else {
                    let key = arg;
                    match rest.get(1).and_then(|hex| parse_hex(hex)) {
                        Some(rgb) => {
                            if let Some(key) = settings.set_color(key, rgb) {
                                opts = settings.opts;
                                notice = Some(format!("{key} = {}", format_hex(rgb)));
                            } else {
                                notice = Some(format!(
                                    "Неизвестный ключ «{key}». Введите colors для списка."
                                ));
                            }
                        }
                        None => {
                            notice = Some(
                                "Формат: color <ключ> <#hex>, например color light_bg #20163a"
                                    .to_string(),
                            );
                        }
                    }
                }
            }
            "config" | "конфиг" => match arg_lower.as_str() {
                "" => {
                    println!("\n{}", settings_text(&settings, &opts));
                    no_clear = true;
                }
                "save" | "сохранить" => {
                    settings.opts = opts;
                    match settings.save() {
                        Ok(path) => notice = Some(format!("Конфиг сохранён: {}", path.display())),
                        Err(e) => notice = Some(format!("Не удалось сохранить конфиг: {e}")),
                    }
                }
                "reload" | "перечитать" => {
                    let warnings = settings.reload();
                    opts = settings.opts;
                    notice = Some(if warnings.is_empty() {
                        "Конфиг перечитан.".to_string()
                    } else {
                        format!("Конфиг перечитан, предупреждения: {}", warnings.join("; "))
                    });
                }
                "path" | "путь" => {
                    println!("  {}", settings.path.display());
                    no_clear = true;
                }
                _ => notice = Some("config: save | reload | path".to_string()),
            },
            "mode" | "menu" | "режим" => {
                match choose_mode_from(&mut input, &opts, &game.start) {
                    Ok((m, l)) => {
                        mode = m;
                        level = l;
                        game = Game::new(game.start.clone());
                        selected = None;
                        targets.clear();
                        notice = Some(format!("Режим: {}, уровень ИИ: {level}.", mode.label()));
                    }
                    Err(e) => notice = Some(format!("Не удалось выбрать режим: {e}")),
                }
            }
            "flip" | "флип" | "f" => {
                opts.flip = !opts.flip;
                settings.opts = opts;
                notice = Some("Доска перевёрнута.".to_string());
            }
            "resign" | "сдаться" => {
                let loser = game.pos.turn;
                game.resigned = Some(loser);
                notice = Some(format!(
                    "{} сдался. Победили {}.",
                    loser.name(),
                    loser.opposite().name()
                ));
            }
            "new" | "n" | "новая" => {
                game = Game::new(game.start.clone());
                selected = None;
                targets.clear();
                notice = Some("Новая партия.".to_string());
            }
            "quit" | "q" | "exit" | "выход" => return Ok(()),
            _ => {
                // 1. Своя фигура на клетке — выбираем её. Это важнее разбора
                // SAN: иначе «c3» сыграет пешкой, хотя на c3 стоит ваш конь.
                if let Some(sq) = render::parse_square(&raw) {
                    if let Some(piece) = game.pos.squares[sq as usize] {
                        if piece.color == game.pos.turn {
                            if selected == Some(sq) {
                                selected = None;
                                targets.clear();
                                notice = Some("Выбор снят.".to_string());
                            } else {
                                selected = Some(sq);
                                let moves: Vec<Move> = generate_legal(&game.pos)
                                    .into_iter()
                                    .filter(|m| m.from == sq)
                                    .collect();
                                targets = moves.iter().map(|m| m.to).collect();
                                let list: Vec<String> =
                                    moves.iter().map(|m| move_to_san(&game.pos, m)).collect();
                                notice = Some(if list.is_empty() {
                                    format!(
                                        "{} — нет легальных ходов",
                                        render::describe_square(&game.pos, sq)
                                    )
                                } else {
                                    format!(
                                        "{} → {}",
                                        render::describe_square(&game.pos, sq),
                                        list.join(", ")
                                    )
                                });
                            }
                            continue;
                        }
                    }
                    // 2. Если фигура выбрана, а клетка — её цель, играем.
                    if let Some(from) = selected {
                        if targets.contains(&sq) {
                            let uci =
                                format!("{}{}", render::square_name(from), render::square_name(sq));
                            if let Ok(mv) = parse_move(&game.pos, &uci) {
                                game.play(mv);
                                selected = None;
                                targets.clear();
                                continue;
                            }
                        }
                    }
                }

                // 3. Ход в шахматной нотации или UCI.
                match parse_move(&game.pos, &raw) {
                    Ok(mv) => {
                        game.play(mv);
                        selected = None;
                        targets.clear();
                    }
                    Err(_) => {
                        if let Some(sq) = render::parse_square(&raw) {
                            match game.pos.squares[sq as usize] {
                                Some(_) => notice = Some("Там не ваша фигура.".to_string()),
                                None => notice = Some("Пустая клетка.".to_string()),
                            }
                        } else {
                            notice =
                                Some(format!("Не понял ход «{raw}». Введите help для справки."));
                        }
                    }
                }
            }
        }
    }
}

/// Сохранить партию в текстовый файл.
pub fn save_game(game: &Game, path: &str) -> std::io::Result<()> {
    let sans = game.sans();
    let content = format!(
        "# terminal-chess save v1\nfen {}\nmoves {}\n",
        game.start.to_fen(),
        sans.join(" ")
    );
    std::fs::write(path, content)
}

/// Загрузить партию из файла.
pub fn load_game(path: &str) -> Result<Game, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut start = Position::start();
    let mut sans: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("fen ") {
            start = Position::from_fen(rest.trim())?;
        } else if let Some(rest) = line.strip_prefix("moves ") {
            sans = rest.split_whitespace().map(|s| s.to_string()).collect();
        }
    }
    let mut game = Game::new(start);
    for san in sans {
        let mv = parse_move(&game.pos, &san)?;
        game.play(mv);
    }
    Ok(game)
}

fn menu_top(opts: &RenderOptions, menu_w: usize) -> String {
    let inner = menu_w - 2;
    let (left, fill, right) = if opts.unicode {
        ("╔══", "═", "╗")
    } else {
        ("+--", "-", "+")
    };
    let label = " РЕЖИМ ";
    let count = inner.saturating_sub(2 + label.chars().count());
    let mut out = String::new();
    if opts.color {
        out.push_str(&ansi_fg(opts.palette.panel_border));
    }
    out.push_str(left);
    if opts.color {
        out.push_str(&ansi_fg(opts.palette.panel_accent));
    }
    out.push_str(label);
    if opts.color {
        out.push_str(&ansi_fg(opts.palette.panel_border));
    }
    out.push_str(&fill.repeat(count));
    out.push_str(right);
    if opts.color {
        out.push_str("\x1b[0m");
    }
    out
}

fn menu_row(text: &str, opts: &RenderOptions, menu_w: usize) -> String {
    let inner = menu_w - 2;
    let text_w = inner - 2;
    let visible = text.chars().count();
    let pad = text_w.saturating_sub(visible);
    let bar = if opts.unicode { "║" } else { "|" };
    if opts.color {
        format!(
            "{}{} {}{}{} {}{}\x1b[0m",
            ansi_fg(opts.palette.panel_border),
            bar,
            ansi_fg(opts.palette.hud_text),
            text,
            " ".repeat(pad),
            ansi_fg(opts.palette.panel_border),
            bar
        )
    } else {
        format!("{bar} {text}{} {bar}", " ".repeat(pad))
    }
}

fn menu_bottom(opts: &RenderOptions, menu_w: usize) -> String {
    let inner = menu_w - 2;
    let (left, fill, right) = if opts.unicode {
        ("╚", "═", "╝")
    } else {
        ("+", "-", "+")
    };
    if opts.color {
        format!(
            "{}{}{}{}\x1b[0m",
            ansi_fg(opts.palette.panel_border),
            left,
            fill.repeat(inner),
            right
        )
    } else {
        format!("{left}{}{right}", fill.repeat(inner))
    }
}

/// Меню выбора режима (экран интерфейса: доска + список режимов).
pub fn choose_mode(opts: &RenderOptions, start: &Position) -> io::Result<(Mode, u8)> {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    choose_mode_from(&mut input, opts, start)
}

/// Меню режима с произвольным потоком ввода (для REPL и тестов).
pub fn choose_mode_from<R: BufRead>(
    input: &mut R,
    opts: &RenderOptions,
    start: &Position,
) -> io::Result<(Mode, u8)> {
    let tty = io::stdout().is_terminal();
    if tty {
        print!("\x1b[2J\x1b[H");
    }
    let menu_w = render::board_width(opts).saturating_sub(2).max(30);
    print!("\n{}", render::render_board(start, opts, None, None, &[]));
    println!();
    println!("  {}", menu_top(opts, menu_w));
    println!("  {}", menu_row("[1] белые против ИИ", opts, menu_w));
    println!("  {}", menu_row("[2] чёрные против ИИ", opts, menu_w));
    println!("  {}", menu_row("[3] ИИ против ИИ", opts, menu_w));
    println!("  {}", menu_row("[4] двое за доской", opts, menu_w));
    println!("  {}", menu_bottom(opts, menu_w));
    let info = format!(
        "  тема {} · поле {} · в игре: settings",
        opts.theme.label(),
        opts.size.label()
    );
    if opts.color {
        println!("{}{}\x1b[0m", ansi_fg(opts.palette.hud_dim), info);
        println!(
            "{}  Enter — белые против ИИ\x1b[0m",
            ansi_fg(opts.palette.hud_dim)
        );
    } else {
        println!("{info}");
        println!("  Enter — белые против ИИ");
    }
    print!("  Режим [1-4]: ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        return Ok((
            Mode::VsAi {
                human_color: Color::White,
            },
            2,
        ));
    }
    if !tty {
        println!();
    }
    let mode = match line.trim() {
        "2" => Mode::VsAi {
            human_color: Color::Black,
        },
        "3" => Mode::AiVsAi,
        "4" => Mode::TwoHumans,
        _ => Mode::VsAi {
            human_color: Color::White,
        },
    };

    let level = match mode {
        Mode::TwoHumans => 2,
        _ => {
            println!("  Сложность: 1) легко  2) средне  3) сложно   (Enter — средне)");
            print!("  Уровень [1-3]: ");
            let _ = io::stdout().flush();
            let mut l2 = String::new();
            if input.read_line(&mut l2)? == 0 {
                return Ok((mode, 2));
            }
            if !tty {
                println!();
            }
            match l2.trim() {
                "1" => 1,
                "3" => 3,
                _ => 2,
            }
        }
    };
    Ok((mode, level))
}

/// Вспомогательное: текст оценки для панели.
pub fn score_text(game: &Game) -> String {
    format_score(evaluate_white(&game.pos))
}
