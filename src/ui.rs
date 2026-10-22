//! Интерфейс: меню режимов, игровой цикл, команды, панель состояния.

use std::io::{self, BufRead, IsTerminal, Write};
use std::time::Duration;

use crate::board::{file_of, Color, PieceKind, Position, Sq};
use crate::book;
use crate::engine::{format_score, Limits, Searcher};
use crate::eval::evaluate_white;
use crate::hash::hash_position;
use crate::moves::{generate_legal, make_move, Move};
use crate::pgn;
use crate::render::{self, RenderOptions};
use crate::rules::{in_check, insufficient_material};
use crate::san::{move_to_san, parse_move};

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
const PANEL_BG: (u8, u8, u8) = (16, 7, 30);
const PANEL_BORDER: (u8, u8, u8) = (0, 190, 220);
const PANEL_ACCENT: (u8, u8, u8) = (255, 70, 200);
const HUD_TEXT: (u8, u8, u8) = (220, 200, 255);
const HUD_DIM: (u8, u8, u8) = (120, 95, 155);
const HUD_GREEN: (u8, u8, u8) = (57, 255, 136);
const HUD_RED: (u8, u8, u8) = (255, 80, 110);
const HUD_WHITE: (u8, u8, u8) = (0, 244, 255);
const HUD_BLACK: (u8, u8, u8) = (255, 46, 214);

type Rgb = (u8, u8, u8);

fn ansi_fg(c: Rgb) -> String {
    format!("\x1b[38;2;{};{};{}m", c.0, c.1, c.2)
}

fn ansi_bg(c: Rgb) -> String {
    format!("\x1b[48;2;{};{};{}m", c.0, c.1, c.2)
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
        out.push_str(&ansi_bg(PANEL_BG));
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
    let (left, title, rest, right, fill, fill_n) = if opts.unicode {
        ("╔═ ", "◢ HUD", "// 2077", "╗", '═', PANEL_W - 18)
    } else {
        ("+- ", "HUD", "// 2077", "+", '-', PANEL_W - 16)
    };
    let mut out = String::new();
    if opts.color {
        out.push_str(&ansi_bg(PANEL_BG));
        out.push_str(&ansi_fg(PANEL_BORDER));
    }
    out.push_str(left);
    out.push_str(title);
    if opts.color {
        out.push_str(&ansi_fg(PANEL_ACCENT));
    }
    out.push(' ');
    out.push_str(rest);
    if opts.color {
        out.push_str(&ansi_fg(PANEL_BORDER));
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
        panel_border_line(opts, "╠", "═", "╣", PANEL_ACCENT)
    } else {
        panel_border_line(opts, "+", "-", "+", PANEL_ACCENT)
    }
}

fn panel_bottom(opts: &RenderOptions) -> String {
    if opts.unicode {
        panel_border_line(opts, "╚", "═", "╝", PANEL_BORDER)
    } else {
        panel_border_line(opts, "+", "-", "+", PANEL_BORDER)
    }
}

/// Строка панели: части текста с необязательным цветом, ровно 28 колонок.
fn panel_row(parts: &[(&str, Option<Rgb>)], opts: &RenderOptions) -> String {
    let max = PANEL_W - 4;
    let mut body = String::new();
    let mut used = 0;
    for (text, color) in parts {
        if used >= max {
            break;
        }
        let take: String = text.chars().take(max - used).collect();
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
        out.push_str(&ansi_bg(PANEL_BG));
        out.push_str(&ansi_fg(PANEL_BORDER));
    }
    out.push_str(bar);
    out.push(' ');
    out.push_str(&body);
    out.push_str(&" ".repeat(pad));
    out.push(' ');
    if opts.color {
        out.push_str(&ansi_fg(PANEL_BORDER));
    }
    out.push_str(bar);
    if opts.color {
        out.push_str("\x1b[0m");
    }
    out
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
        .map(|kind| render::piece_glyph(*kind, color, opts.unicode, opts.color))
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

/// Правая панель: ровно `BOARD_H` строк.
fn hud_lines(game: &Game, opts: &RenderOptions, mode: Mode, level: u8) -> Vec<String> {
    let st = status(game);
    let eval = evaluate_white(&game.pos);
    let balance = material_balance(game);
    let (by_white, by_black) = captured_pieces(game);
    let sans = game.sans();
    let mut rows = Vec::with_capacity(render::BOARD_H);

    rows.push(panel_header(opts));

    let turn_name = if game.pos.turn == Color::White {
        "БЕЛЫЕ"
    } else {
        "ЧЁРНЫЕ"
    };
    let turn_color = if game.pos.turn == Color::White {
        HUD_WHITE
    } else {
        HUD_BLACK
    };
    let mut turn_parts: Vec<(&str, Option<Rgb>)> =
        vec![("● ", Some(turn_color)), (turn_name, Some(turn_color))];
    if st == Status::Check {
        turn_parts.push((" · ШАХ", Some(HUD_RED)));
    }
    rows.push(panel_row(&turn_parts, opts));

    let last_text = sans.last().map(String::as_str).unwrap_or("—");
    let last_row = format!("последний  {last_text}");
    rows.push(panel_row(&[(last_row.as_str(), Some(HUD_TEXT))], opts));

    let (eval_label, eval_text, eval_color, fill) = match st {
        Status::Checkmate(winner) | Status::Resigned(winner) => (
            "итог ",
            if winner == Color::White { "1-0" } else { "0-1" }.to_string(),
            if winner == Color::White {
                HUD_GREEN
            } else {
                HUD_RED
            },
            if winner == Color::White { 10 } else { 0 },
        ),
        Status::Stalemate | Status::DrawRepetition | Status::DrawFifty | Status::DrawMaterial => {
            ("итог ", "½-½".to_string(), HUD_DIM, 5)
        }
        _ => (
            "оценка ",
            format!("{:+.2}", eval as f64 / 100.0),
            if eval >= 0 { HUD_GREEN } else { HUD_RED },
            (((eval.clamp(-500, 500) + 500) / 100) as usize).min(10),
        ),
    };
    let (full, empty) = if opts.unicode {
        ("█", "░")
    } else {
        ("#", "-")
    };
    let full_part = full.repeat(fill);
    let empty_part = empty.repeat(10 - fill);
    rows.push(panel_row(
        &[
            (eval_label, Some(HUD_DIM)),
            (eval_text.as_str(), Some(eval_color)),
            (" ", Some(HUD_DIM)),
            (full_part.as_str(), Some(eval_color)),
            (empty_part.as_str(), Some(HUD_DIM)),
        ],
        opts,
    ));

    let balance_text = format!("{:+}", balance);
    let balance_color = if balance > 0 {
        HUD_GREEN
    } else if balance < 0 {
        HUD_RED
    } else {
        HUD_DIM
    };
    let material = format!("материал {}  ·  ход #{}", balance_text, game.pos.fullmove);
    rows.push(panel_row(&[(material.as_str(), Some(balance_color))], opts));

    rows.push(panel_sep(opts));
    rows.push(panel_row(&[("ТРОФЕИ", Some(HUD_DIM))], opts));
    let white_trophies = trophy_glyphs(&by_white, Color::Black, opts);
    let black_trophies = trophy_glyphs(&by_black, Color::White, opts);
    rows.push(panel_row(
        &[
            ("белые: ", Some(HUD_DIM)),
            (white_trophies.as_str(), Some(HUD_BLACK)),
        ],
        opts,
    ));
    rows.push(panel_row(
        &[
            ("чёрные: ", Some(HUD_DIM)),
            (black_trophies.as_str(), Some(HUD_WHITE)),
        ],
        opts,
    ));

    rows.push(panel_sep(opts));
    rows.push(panel_row(&[("ХОДЫ", Some(HUD_DIM))], opts));
    let chunks: Vec<&[String]> = sans.chunks(2).collect();
    let first = chunks.len().saturating_sub(4);
    let mut shown = 0;
    if chunks.is_empty() {
        rows.push(panel_row(&[("—", Some(HUD_DIM))], opts));
        shown = 1;
    }
    for (i, chunk) in chunks.iter().enumerate().skip(first) {
        let text = if chunk.len() == 2 {
            format!("{}. {} {}", i + 1, chunk[0], chunk[1])
        } else {
            format!("{}. {}", i + 1, chunk[0])
        };
        let color = if i + 1 == chunks.len() {
            HUD_GREEN
        } else {
            HUD_TEXT
        };
        rows.push(panel_row(&[(text.as_str(), Some(color))], opts));
        shown += 1;
    }
    for _ in shown..4 {
        rows.push(panel_row(&[], opts));
    }

    rows.push(panel_sep(opts));
    let mode_text = format!("режим  {} · ур. {}", mode.short_label(opts.unicode), level);
    rows.push(panel_row(&[(mode_text.as_str(), Some(HUD_TEXT))], opts));
    rows.push(panel_bottom(opts));
    debug_assert_eq!(rows.len(), render::BOARD_H);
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
            HUD_RED
        } else {
            HUD_GREEN
        };
        (note.to_string(), color)
    } else if st.is_over() {
        (st.text(), PANEL_ACCENT)
    } else {
        (
            format!(
                "ход #{} · материал {:+} · оценка {:+.2}",
                game.pos.fullmove,
                material_balance(game),
                evaluate_white(&game.pos) as f64 / 100.0
            ),
            HUD_DIM,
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
    let text = "  [h]elp  [m]oves  [u]ndo  [f]lip  [q]uit";
    if opts.color {
        format!("{}{}\x1b[0m", ansi_fg(HUD_DIM), text)
    } else {
        text.to_string()
    }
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
    let hud = hud_lines(game, opts, mode, level);
    debug_assert_eq!(board.len(), hud.len());

    let mut out = String::new();
    out.push(' ');
    out.push_str(&render::title_line(opts));
    if opts.color {
        out.push_str("\x1b[38;2;120;95;155m  ·  терминальные шахматы\x1b[0m");
    } else {
        out.push_str("  ·  терминальные шахматы");
    }
    out.push('\n');
    for (b, h) in board.iter().zip(hud.iter()) {
        out.push(' ');
        out.push_str(b);
        out.push_str("  ");
        out.push_str(h);
        out.push('\n');
    }
    out.push_str(&footer_line(game, opts, notice));
    out.push('\n');
    out.push_str(&controls_line(opts));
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

fn help_text() -> String {
    "\
Команды:
  help, ?          — эта справка
  board, b         — перерисовать доску
  moves, m         — список ходов
  legal [e2]       — легальные ходы (все или из клетки)
  undo             — откатить последний ход
  fen              — текущая позиция в FEN
  pgn              — партия в PGN
  save [файл]      — сохранить партию
  load <файл>      — загрузить партию
  level <1|2|3>    — сложность ИИ
  mode             — выбрать режим заново (новая партия)
  flip             — перевернуть доску
  resign           — сдаться
  new              — новая партия
  quit, q          — выход

Ход вводится в шахматной нотации (e4, Nf3, exd5, O-O, e8=Q) или UCI (e2e4).
Можно нажать на клетку: e2 — покажет легальные ходы этой фигуры;
повторный ввод той же клетки снимает выбор."
        .to_string()
}

/// Основной игровой цикл.
pub fn run(opts: RenderOptions, mut mode: Mode, mut level: u8, start: Position) -> io::Result<()> {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut game = Game::new(start);
    let mut opts = opts;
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
            print!("  ИИ ({}) думает... ", ai_color.name());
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
        print!("  Ваш ход → ");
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
        let arg = parts.next().unwrap_or("").to_string();

        match cmd.as_str() {
            "help" | "?" | "помощь" => {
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
                let square = render::parse_square(&arg);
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
                let path = if arg.is_empty() {
                    "chess.chesssave"
                } else {
                    arg.as_str()
                };
                notice = Some(match save_game(&game, path) {
                    Ok(()) => format!("Сохранено: {path}"),
                    Err(e) => format!("Не удалось сохранить: {e}"),
                });
            }
            "load" => {
                if arg.is_empty() {
                    notice = Some("Укажи файл: load <файл>".to_string());
                } else {
                    match load_game(&arg) {
                        Ok(g) => {
                            game = g;
                            selected = None;
                            targets.clear();
                            notice = Some(format!("Загружено: {arg}"));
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
            "flip" | "флип" => {
                opts.flip = !opts.flip;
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

/// Ширина рамки меню: совпадает с шириной доски (40 колонок).
const MENU_W: usize = 38;
const MENU_INNER: usize = MENU_W - 2;
const MENU_TEXT_W: usize = MENU_INNER - 2;

fn menu_top(opts: &RenderOptions) -> String {
    let (left, fill, right) = if opts.unicode {
        ("╔══", "═", "╗")
    } else {
        ("+--", "-", "+")
    };
    let label = " РЕЖИМ ";
    let count = MENU_INNER.saturating_sub(2 + label.chars().count());
    let mut out = String::new();
    if opts.color {
        out.push_str(&ansi_fg(PANEL_BORDER));
    }
    out.push_str(left);
    if opts.color {
        out.push_str(&ansi_fg(PANEL_ACCENT));
    }
    out.push_str(label);
    if opts.color {
        out.push_str(&ansi_fg(PANEL_BORDER));
    }
    out.push_str(&fill.repeat(count));
    out.push_str(right);
    if opts.color {
        out.push_str("\x1b[0m");
    }
    out
}

fn menu_row(text: &str, opts: &RenderOptions) -> String {
    let visible = text.chars().count();
    let pad = MENU_TEXT_W.saturating_sub(visible);
    let bar = if opts.unicode { "║" } else { "|" };
    if opts.color {
        format!(
            "{}{} {}{}{} {}{}\x1b[0m",
            ansi_fg(PANEL_BORDER),
            bar,
            ansi_fg(HUD_TEXT),
            text,
            " ".repeat(pad),
            ansi_fg(PANEL_BORDER),
            bar
        )
    } else {
        format!("{bar} {text}{} {bar}", " ".repeat(pad))
    }
}

fn menu_bottom(opts: &RenderOptions) -> String {
    let (left, fill, right) = if opts.unicode {
        ("╚", "═", "╝")
    } else {
        ("+", "-", "+")
    };
    if opts.color {
        format!(
            "{}{}{}{}\x1b[0m",
            ansi_fg(PANEL_BORDER),
            left,
            fill.repeat(MENU_INNER),
            right
        )
    } else {
        format!("{left}{}{right}", fill.repeat(MENU_INNER))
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
    print!("\n{}", render::render_board(start, opts, None, None, &[]));
    println!();
    println!("  {}", menu_top(opts));
    println!("  {}", menu_row("[1] человек (белые) против ИИ", opts));
    println!("  {}", menu_row("[2] человек (чёрные) против ИИ", opts));
    println!("  {}", menu_row("[3] ИИ против ИИ", opts));
    println!("  {}", menu_row("[4] двое за одной доской", opts));
    println!("  {}", menu_bottom(opts));
    if opts.color {
        println!(
            "{}  Enter — человек (белые) против ИИ\x1b[0m",
            ansi_fg(HUD_DIM)
        );
    } else {
        println!("  Enter — человек (белые) против ИИ");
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
