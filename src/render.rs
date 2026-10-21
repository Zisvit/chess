//! Рендер доски в терминале: ANSI-цвета, юникод-фигуры, подсветки.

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

// Цвета подобраны так, чтобы и белые, и чёрные фигуры читались на обоих квадратах:
// худший контраст — около 2.5:1, а тёмный контур/заливка глифа различают стороны.
const LIGHT_BG: (u8, u8, u8) = (181, 161, 122);
const DARK_BG: (u8, u8, u8) = (150, 120, 85);
const LAST_LIGHT_BG: (u8, u8, u8) = (232, 214, 120);
const LAST_DARK_BG: (u8, u8, u8) = (176, 152, 66);
const SEL_LIGHT_BG: (u8, u8, u8) = (150, 205, 140);
const SEL_DARK_BG: (u8, u8, u8) = (110, 158, 100);
const CHECK_LIGHT_BG: (u8, u8, u8) = (226, 128, 118);
const CHECK_DARK_BG: (u8, u8, u8) = (172, 78, 70);
const WHITE_FG: (u8, u8, u8) = (255, 255, 255);
const BLACK_FG: (u8, u8, u8) = (28, 28, 28);
const DOT_FG: (u8, u8, u8) = (90, 90, 90);
const CAPTURE_FG: (u8, u8, u8) = (225, 60, 60);

const WHITE_GLYPHS: [char; 6] = ['♙', '♘', '♗', '♖', '♕', '♔'];
const BLACK_GLYPHS: [char; 6] = ['♟', '♞', '♝', '♜', '♛', '♚'];

fn bg_code(rgb: (u8, u8, u8)) -> String {
    format!("\x1b[48;2;{};{};{}m", rgb.0, rgb.1, rgb.2)
}

fn fg_code(rgb: (u8, u8, u8)) -> String {
    format!("\x1b[38;2;{};{};{}m", rgb.0, rgb.1, rgb.2)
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

    let check_sq =
        crate::rules::king_square(pos, pos.turn).filter(|_| crate::rules::in_check(pos, pos.turn));

    let mut out = String::new();
    // Заголовок с файлами.
    out.push_str("   ");
    for f in &files {
        out.push_str(&format!(
            " {} ",
            if opts.color {
                fg_code((120, 120, 120))
            } else {
                String::new()
            }
        ));
        out.push((b'a' + *f as u8) as char);
        out.push_str(" ");
        if opts.color {
            out.push_str("\x1b[0m");
        }
    }
    out.push('\n');

    for r in &ranks {
        out.push_str(&format!(
            "{}  ",
            if opts.color {
                fg_code((120, 120, 120))
            } else {
                String::new()
            }
        ));
        out.push_str(&(r + 1).to_string());
        out.push(' ');
        if opts.color {
            out.push_str("\x1b[0m");
        }

        for f in &files {
            let sq = make_sq(*f, *r);
            let is_light = (f + r) % 2 == 1;
            let mut background = if is_light { LIGHT_BG } else { DARK_BG };

            if let Some(mv) = last_move {
                if mv.from == sq || mv.to == sq {
                    background = if is_light {
                        LAST_LIGHT_BG
                    } else {
                        LAST_DARK_BG
                    };
                }
            }
            if selected == Some(sq) {
                background = if is_light { SEL_LIGHT_BG } else { SEL_DARK_BG };
            }
            if check_sq == Some(sq) {
                background = if is_light {
                    CHECK_LIGHT_BG
                } else {
                    CHECK_DARK_BG
                };
            }

            let piece = pos.squares[sq as usize];
            let is_target = targets.contains(&sq);
            let (content, foreground) = match piece {
                Some(p) => {
                    let fg = if is_target {
                        CAPTURE_FG
                    } else if p.color == Color::White {
                        WHITE_FG
                    } else {
                        BLACK_FG
                    };
                    (glyph(p, opts.unicode), fg)
                }
                None => {
                    if is_target {
                        ('·', DOT_FG)
                    } else {
                        (' ', WHITE_FG)
                    }
                }
            };

            if opts.color {
                out.push_str(&bg_code(background));
                out.push_str(&fg_code(foreground));
                out.push_str("\x1b[1m");
                out.push(' ');
                out.push(content);
                out.push(' ');
                out.push_str("\x1b[0m");
            } else {
                out.push(' ');
                out.push(content);
                out.push(' ');
            }
        }
        out.push('\n');
    }

    // Нижняя строка с файлами.
    out.push_str("   ");
    for f in &files {
        out.push_str(&format!(
            " {} ",
            if opts.color {
                fg_code((120, 120, 120))
            } else {
                String::new()
            }
        ));
        out.push((b'a' + *f as u8) as char);
        out.push(' ');
        if opts.color {
            out.push_str("\x1b[0m");
        }
    }
    out.push('\n');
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
