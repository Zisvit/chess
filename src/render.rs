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
const LIGHT_BG: (u8, u8, u8) = (44, 16, 84);
const DARK_BG: (u8, u8, u8) = (15, 6, 30);
const LAST_BG: (u8, u8, u8) = (92, 28, 128);
const SEL_BG: (u8, u8, u8) = (0, 82, 98);
const CHECK_BG: (u8, u8, u8) = (132, 14, 46);
const TARGET_BG: (u8, u8, u8) = (8, 54, 40);
const CAPTURE_BG: (u8, u8, u8) = (88, 12, 38);
const WHITE_FG: (u8, u8, u8) = (0, 244, 255);
const BLACK_FG: (u8, u8, u8) = (255, 46, 214);
const DOT_FG: (u8, u8, u8) = (57, 255, 136);
const CAPTURE_FG: (u8, u8, u8) = (255, 88, 110);
const LABEL_FG: (u8, u8, u8) = (0, 210, 235);
const LABEL_RIGHT_FG: (u8, u8, u8) = (255, 70, 200);
const RULE_A: (u8, u8, u8) = (0, 240, 255);
const RULE_B: (u8, u8, u8) = (255, 43, 214);

/// Ширина клетки в символах (поле крупнее классических 3 символов).
const CELL_W: usize = 7;
/// Высота клетки в строках: верх/центр/низ.
const CELL_H: usize = 3;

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

fn glyph(piece: Piece, unicode: bool) -> char {
    if unicode {
        if piece.color == Color::White {
            WHITE_GLYPHS[piece.kind.index()]
        } else {
            BLACK_GLYPHS[piece.kind.index()]
        }
    } else if piece.color == Color::White {
        piece.kind.char().to_ascii_uppercase()
    } else {
        piece.kind.char()
    }
}

/// Нарисовать доску.
pub fn render_board(
    pos: &Position,
    opts: &RenderOptions,
    last_move: Option<&Move>,
    selected: Option<Sq>,
    targets: &[Sq],
) -> String {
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
    let rule_ch = if opts.unicode { '═' } else { '=' };
    let dot = if opts.unicode { DOT } else { '*' };
    let board_w = files.len() * CELL_W;
    let width = 4 + board_w + 4;

    let mut out = String::new();

    // Верхняя неоновая линейка с названием.
    let title = if opts.unicode {
        "▚▞ CYBER CHESS ▞▚"
    } else {
        "==[ CYBER CHESS ]=="
    };
    let mut rule = String::from("  ");
    rule.push_str(title);
    rule.push_str(
        &rule_ch
            .to_string()
            .repeat(width.saturating_sub(2 + title.chars().count())),
    );
    if opts.color {
        out.push_str(&neon_line(&rule));
    } else {
        out.push_str(&rule);
    }
    out.push('\n');

    // Верхние файлы.
    out.push_str(&file_labels(&files, opts));
    out.push('\n');

    for r in &ranks {
        for row in 0..CELL_H {
            let mid = row == CELL_H / 2;

            if mid {
                if opts.color {
                    out.push_str(&fg_code(LABEL_FG));
                    out.push_str("\x1b[1m");
                }
                out.push_str(&format!(" {} ", r + 1));
                if opts.color {
                    out.push_str("\x1b[0m");
                }
            } else {
                out.push_str("   ");
            }
            if opts.color {
                out.push_str(&fg_code(LABEL_FG));
            }
            out.push(bar);
            if opts.color {
                out.push_str("\x1b[0m");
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

                // Неоновое свечение клетки под фигурой.
                if let Some(p) = piece {
                    let glow = if p.color == Color::White {
                        WHITE_FG
                    } else {
                        BLACK_FG
                    };
                    background = blend(background, glow, 12);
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
                    0 => shade(background, 138),
                    2 => shade(background, 70),
                    _ => background,
                };

                let foreground = match piece {
                    Some(_) if is_target => CAPTURE_FG,
                    Some(_) if check_sq == Some(sq) => (255, 255, 255),
                    Some(p) if p.color == Color::White => WHITE_FG,
                    Some(_) => BLACK_FG,
                    None => DOT_FG,
                };

                // В цветном режиме фигура — неоновый «чип» с рамкой и буквой.
                let (content, foreground) = if opts.color {
                    if let Some(p) = piece {
                        let letter = p.kind.char().to_ascii_uppercase();
                        let ink = foreground;
                        let frame = shade(ink, 65);
                        let (chip, ink) = if opts.unicode {
                            match row {
                                0 => ("╭───╮".to_string(), frame),
                                1 => (format!("│ {letter} │"), ink),
                                _ => ("╰───╯".to_string(), frame),
                            }
                        } else {
                            match row {
                                0 => ("+---+".to_string(), frame),
                                1 => (format!("| {letter} |"), ink),
                                _ => ("+---+".to_string(), frame),
                            }
                        };
                        (format!("{:^width$}", chip, width = CELL_W), ink)
                    } else if is_target && mid {
                        (format!("{:^width$}", dot, width = CELL_W), foreground)
                    } else {
                        (" ".repeat(CELL_W), foreground)
                    }
                } else if mid {
                    let ch = match piece {
                        Some(p) => glyph(p, opts.unicode),
                        None if is_target => dot,
                        None => ' ',
                    };
                    (format!("{:^width$}", ch, width = CELL_W), foreground)
                } else {
                    (" ".repeat(CELL_W), foreground)
                };

                if opts.color {
                    out.push_str(&bg_code(background));
                    out.push_str(&fg_code(foreground));
                    if piece.is_some() {
                        out.push_str("\x1b[1m");
                    }
                    out.push_str(&content);
                    out.push_str("\x1b[0m");
                } else {
                    out.push_str(&content);
                }
            }

            if opts.color {
                out.push_str(&fg_code(LABEL_RIGHT_FG));
                out.push_str("\x1b[1m");
            }
            out.push(bar);
            out.push(' ');
            if mid {
                out.push((b'1' + *r as u8) as char);
            } else {
                out.push(' ');
            }
            out.push(' ');
            if opts.color {
                out.push_str("\x1b[0m");
            }
            out.push('\n');
        }
    }

    // Нижние файлы.
    out.push_str(&file_labels(&files, opts));
    out.push('\n');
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
        Some(p) => format!(
            "{}{} на {}",
            if p.color == Color::White {
                "белые"
            } else {
                "чёрные"
            },
            match p.kind {
                PieceKind::Pawn => "пешка",
                PieceKind::Knight => "конь",
                PieceKind::Bishop => "слон",
                PieceKind::Rook => "ладья",
                PieceKind::Queen => "ферзь",
                PieceKind::King => "король",
            },
            sq_name(sq)
        ),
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
