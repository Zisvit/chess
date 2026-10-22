//! Рендер доски в терминале: киберпанк-палитра, неоновые чипы фигур, подсветки.

use crate::board::{file_of, make_sq, rank_of, sq_name, Color, Piece, PieceKind, Position, Sq};
use crate::moves::Move;

/// Настройки отображения.
#[derive(Clone, Copy, Debug)]
pub struct RenderOptions {
    /// ANSI-цвета.
    pub color: bool,
    /// Юникод-фигуры (иначе ASCII).
    pub unicode: bool,
    /// Доска «от чёрных» (перевёрнутая).
    pub flip: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        RenderOptions {
            color: true,
            unicode: true,
            flip: false,
        }
    }
}

// Киберпанк-палитра: тёмный неоновый грид, циан — белые, маджента — чёрные.
const LIGHT_BG: (u8, u8, u8) = (32, 22, 58);
const DARK_BG: (u8, u8, u8) = (12, 8, 24);
const LAST_BG: (u8, u8, u8) = (96, 52, 8);
const SEL_BG: (u8, u8, u8) = (0, 70, 84);
const CHECK_BG: (u8, u8, u8) = (120, 16, 42);
const TARGET_BG: (u8, u8, u8) = (8, 48, 34);
const CAPTURE_BG: (u8, u8, u8) = (80, 12, 30);
const WHITE_FG: (u8, u8, u8) = (210, 255, 255);
const BLACK_FG: (u8, u8, u8) = (255, 70, 225);
// Тёмная подложка под фигурой: светлый глиф на ней читается лучше,
// чем на подсвеченной клетке.
const WHITE_GLOW: (u8, u8, u8) = (0, 70, 95);
const BLACK_GLOW: (u8, u8, u8) = (90, 0, 80);
const DOT_FG: (u8, u8, u8) = (57, 255, 136);
const CAPTURE_FG: (u8, u8, u8) = (255, 88, 110);
const LABEL_FG: (u8, u8, u8) = (0, 210, 235);
const LABEL_RIGHT_FG: (u8, u8, u8) = (255, 70, 200);
const RULE_A: (u8, u8, u8) = (0, 240, 255);
const RULE_B: (u8, u8, u8) = (255, 43, 214);

/// Ширина клетки в символах: крупное поле, но всё ещё влезает в 80 колонок.
pub const CELL_W: usize = 5;
/// Высота клетки в строках: верх/центр/низ.
const CELL_H: usize = 3;
/// Ширина области клеток без рамки и координат.
pub const BOARD_W: usize = 8 * CELL_W;
/// Высота доски вместе с верхней и нижней строкой файлов.
pub const BOARD_H: usize = 8 * CELL_H + 2;

const WHITE_GLYPHS: [char; 6] = ['♙', '♘', '♗', '♖', '♕', '♔'];
const BLACK_GLYPHS: [char; 6] = ['♟', '♞', '♝', '♜', '♛', '♚'];
const DOT: char = '◆';

fn bg_code(rgb: (u8, u8, u8)) -> String {
    format!("\x1b[48;2;{};{};{}m", rgb.0, rgb.1, rgb.2)
}

fn fg_code(rgb: (u8, u8, u8)) -> String {
    format!("\x1b[38;2;{};{};{}m", rgb.0, rgb.1, rgb.2)
}

/// Умножить яркость цвета на процент (для верхней/нижней полосы клетки).
fn shade(rgb: (u8, u8, u8), percent: u16) -> (u8, u8, u8) {
    (
        (rgb.0 as u16 * percent / 100).min(255) as u8,
        (rgb.1 as u16 * percent / 100).min(255) as u8,
        (rgb.2 as u16 * percent / 100).min(255) as u8,
    )
}

/// Смешать два цвета: `percent` — доля второго цвета.
fn blend(a: (u8, u8, u8), b: (u8, u8, u8), percent: u16) -> (u8, u8, u8) {
    let mix = |x: u8, y: u8| ((x as u16 * (100 - percent) + y as u16 * percent) / 100) as u8;
    (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

/// Строка с градиентом циан → маджента (каждый символ своим цветом).
fn neon_line(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let mut out = String::from("\x1b[1m");
    for (i, ch) in chars.into_iter().enumerate() {
        let t = if len <= 1 {
            0.0
        } else {
            i as f32 / (len - 1) as f32
        };
        let r = (RULE_A.0 as f32 + (RULE_B.0 as f32 - RULE_A.0 as f32) * t) as u8;
        let g = (RULE_A.1 as f32 + (RULE_B.1 as f32 - RULE_A.1 as f32) * t) as u8;
        let b = (RULE_A.2 as f32 + (RULE_B.2 as f32 - RULE_A.2 as f32) * t) as u8;
        out.push_str(&fg_code((r, g, b)));
        out.push(ch);
    }
    out.push_str("\x1b[0m");
    out
}

/// Глиф фигуры. `filled` — брать залитый вариант (для цветного режима он
/// читается заметно лучше контурного, сторону различает цвет).
pub fn piece_glyph(kind: PieceKind, color: Color, unicode: bool, filled: bool) -> char {
    if unicode {
        if filled || color == Color::Black {
            BLACK_GLYPHS[kind.index()]
        } else {
            WHITE_GLYPHS[kind.index()]
        }
    } else if color == Color::White {
        kind.char().to_ascii_uppercase()
    } else {
        kind.char()
    }
}

fn glyph(piece: Piece, unicode: bool, filled: bool) -> char {
    piece_glyph(piece.kind, piece.color, unicode, filled)
}

/// Ширина строки доски вместе с координатами.
pub fn board_width() -> usize {
    4 + BOARD_W + 4
}

/// Заголовок с неоновым градиентом.
pub fn title_line(opts: &RenderOptions) -> String {
    let width = board_width();
    let title = if opts.unicode {
        "▚▞ CYBER CHESS ▞▚"
    } else {
        "==[ CYBER CHESS ]=="
    };
    let rule_ch = if opts.unicode { '═' } else { '=' };
    let mut rule = String::from("  ");
    rule.push_str(title);
    rule.push_str(
        &rule_ch
            .to_string()
            .repeat(width.saturating_sub(2 + title.chars().count())),
    );
    if opts.color {
        neon_line(&rule)
    } else {
        rule
    }
}

/// Строки доски без заголовка: подписи файлов сверху/снизу, 24 строки клеток.
/// Ровно [`BOARD_H`] строк — удобно ставить рядом с HUD-панелью.
pub fn board_lines(
    pos: &Position,
    opts: &RenderOptions,
    last_move: Option<&Move>,
    selected: Option<Sq>,
    targets: &[Sq],
) -> Vec<String> {
    let ranks: Vec<usize> = if opts.flip {
        (0..8).collect()
    } else {
        (0..8).rev().collect()
    };
    let files: Vec<usize> = if opts.flip {
        (0..8).rev().collect()
    } else {
        (0..8).collect()
    };

    let check_sq = checked_square(pos);

    let bar = if opts.unicode { '│' } else { '|' };
    let dot = if opts.unicode { DOT } else { '*' };

    let mut lines = Vec::with_capacity(BOARD_H);
    lines.push(file_labels(&files, opts));

    for r in &ranks {
        for row in 0..CELL_H {
            let mid = row == CELL_H / 2;
            let mut line = String::new();

            if mid {
                if opts.color {
                    line.push_str(&fg_code(LABEL_FG));
                    line.push_str("\x1b[1m");
                }
                line.push_str(&format!(" {} ", r + 1));
                if opts.color {
                    line.push_str("\x1b[0m");
                }
            } else {
                line.push_str("   ");
            }
            if opts.color {
                line.push_str(&fg_code(LABEL_FG));
            }
            line.push(bar);
            if opts.color {
                line.push_str("\x1b[0m");
            }

            for f in &files {
                let sq = make_sq(*f, *r);
                let is_light = (f + r) % 2 == 1;
                let mut background = if is_light { LIGHT_BG } else { DARK_BG };

                if let Some(mv) = last_move {
                    if mv.from == sq || mv.to == sq {
                        background = LAST_BG;
                    }
                }

                let piece = pos.squares[sq as usize];
                let is_target = targets.contains(&sq);

                // Тёмная неоновая подложка под фигурой.
                if let Some(p) = piece {
                    let glow = if p.color == Color::White {
                        WHITE_GLOW
                    } else {
                        BLACK_GLOW
                    };
                    background = blend(background, glow, 32);
                }

                if is_target {
                    background = if piece.is_some() {
                        CAPTURE_BG
                    } else {
                        TARGET_BG
                    };
                }
                if selected == Some(sq) {
                    background = SEL_BG;
                }
                if check_sq == Some(sq) {
                    background = CHECK_BG;
                }

                // Верхняя полоса клетки светлее, нижняя темнее — неоновый объём.
                let background = match row {
                    0 => shade(background, 120),
                    2 => shade(background, 82),
                    _ => background,
                };

                let foreground = match piece {
                    Some(_) if is_target => CAPTURE_FG,
                    Some(_) if check_sq == Some(sq) => (255, 255, 255),
                    Some(p) if p.color == Color::White => WHITE_FG,
                    Some(_) => BLACK_FG,
                    None => DOT_FG,
                };

                // В центре клетки — фигура. В цветном режиме обе стороны
                // используют залитые глифы: сторону различает цвет.
                let (content, foreground) = if mid {
                    let ch = match piece {
                        Some(p) => glyph(p, opts.unicode, opts.color),
                        None if is_target => dot,
                        None => ' ',
                    };
                    (format!("{:^width$}", ch, width = CELL_W), foreground)
                } else {
                    (" ".repeat(CELL_W), foreground)
                };

                if opts.color {
                    line.push_str(&bg_code(background));
                    line.push_str(&fg_code(foreground));
                    if piece.is_some() {
                        line.push_str("\x1b[1m");
                    }
                    line.push_str(&content);
                    line.push_str("\x1b[0m");
                } else {
                    line.push_str(&content);
                }
            }

            if opts.color {
                line.push_str(&fg_code(LABEL_RIGHT_FG));
                line.push_str("\x1b[1m");
            }
            line.push(bar);
            line.push(' ');
            if mid {
                line.push((b'1' + *r as u8) as char);
            } else {
                line.push(' ');
            }
            line.push(' ');
            if opts.color {
                line.push_str("\x1b[0m");
            }
            lines.push(line);
        }
    }

    lines.push(file_labels(&files, opts));
    lines
}

/// Нарисовать доску с заголовком (для меню и одиночного вывода).
pub fn render_board(
    pos: &Position,
    opts: &RenderOptions,
    last_move: Option<&Move>,
    selected: Option<Sq>,
    targets: &[Sq],
) -> String {
    let mut out = title_line(opts);
    out.push('\n');
    for line in board_lines(pos, opts, last_move, selected, targets) {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Подписи файлов (`a`…`h`) по ширине клетки.
fn file_labels(files: &[usize], opts: &RenderOptions) -> String {
    let mut out = String::from("    ");
    for f in files {
        if opts.color {
            out.push_str(&fg_code(LABEL_FG));
            out.push_str("\x1b[1m");
        }
        out.push_str(&format!(
            "{:^width$}",
            (b'a' + *f as u8) as char,
            width = CELL_W
        ));
        if opts.color {
            out.push_str("\x1b[0m");
        }
    }
    out
}

/// Однострочное описание позиции (для логов и тестов).
pub fn describe_square(pos: &Position, sq: Sq) -> String {
    match pos.squares[sq as usize] {
        Some(p) => {
            let white = p.color == Color::White;
            let (adj, noun) = match p.kind {
                PieceKind::Pawn => (if white { "белая" } else { "чёрная" }, "пешка"),
                PieceKind::Knight => (if white { "белый" } else { "чёрный" }, "конь"),
                PieceKind::Bishop => (if white { "белый" } else { "чёрный" }, "слон"),
                PieceKind::Rook => (if white { "белая" } else { "чёрная" }, "ладья"),
                PieceKind::Queen => (if white { "белый" } else { "чёрный" }, "ферзь"),
                PieceKind::King => (if white { "белый" } else { "чёрный" }, "король"),
            };
            format!("{adj} {noun} на {}", sq_name(sq))
        }
        None => format!("пусто {}", sq_name(sq)),
    }
}

/// Поле, на котором стоит король (для отметки шаха).
pub fn checked_square(pos: &Position) -> Option<Sq> {
    crate::rules::king_square(pos, pos.turn).filter(|_| crate::rules::in_check(pos, pos.turn))
}

/// Клетки, атакованные фигурой на `sq` (для подсказок).
pub fn attacked_squares(pos: &Position, sq: Sq) -> Vec<Sq> {
    let mut out = Vec::new();
    let piece = match pos.squares[sq as usize] {
        Some(p) => p,
        None => return out,
    };
    let dirs: &[i32] = match piece.kind {
        PieceKind::Knight => &crate::rules::KNIGHT_OFFSETS,
        PieceKind::Bishop => &crate::rules::BISHOP_OFFSETS,
        PieceKind::Rook => &crate::rules::ROOK_OFFSETS,
        PieceKind::Queen => &crate::rules::QUEEN_OFFSETS,
        PieceKind::King => &crate::rules::KING_OFFSETS,
        PieceKind::Pawn => return out,
    };
    for &d in dirs {
        let mut t = sq as i32 + d;
        while crate::board::on_board(t) {
            out.push(t as Sq);
            if pos.squares[t as usize].is_some() {
                break;
            }
            t += d;
        }
    }
    out
}

/// Клетка в формате «e4» из пользовательского ввода.
pub fn parse_square(input: &str) -> Option<Sq> {
    let s = input.trim().to_lowercase();
    let bytes = s.as_bytes();
    if bytes.len() != 2 {
        return None;
    }
    if !(b'a'..=b'h').contains(&bytes[0]) || !(b'1'..=b'8').contains(&bytes[1]) {
        return None;
    }
    Some(make_sq(
        (bytes[0] - b'a') as usize,
        (bytes[1] - b'1') as usize,
    ))
}

/// Имя квадрата (дубль `board::sq_name` для удобства рендера).
pub fn square_name(sq: Sq) -> String {
    sq_name(sq)
}

/// Файл и ранг квадрата (для подписей).
pub fn square_coords(sq: Sq) -> (usize, usize) {
    (file_of(sq), rank_of(sq))
}
