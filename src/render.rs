//! Рендер доски: темы, размеры клетки, фигуры и подсветки.

use crate::board::{file_of, make_sq, rank_of, sq_name, Color, Piece, PieceKind, Position, Sq};
use crate::moves::Move;
use crate::theme::{BoardSize, Palette, PieceChoice, PieceStyle, Rgb, ThemeName};

/// Настройки отображения.
#[derive(Clone, Copy, Debug)]
pub struct RenderOptions {
    /// ANSI-цвета.
    pub color: bool,
    /// Юникод-фигуры (иначе ASCII).
    pub unicode: bool,
    /// Доска «от чёрных» (перевёрнутая).
    pub flip: bool,
    /// Тема.
    pub theme: ThemeName,
    /// Разрешённая палитра (тема + цветовые оверрайды).
    pub palette: Palette,
    /// Пресет размера клетки.
    pub size: BoardSize,
    /// Стиль фигур (`auto` — по теме).
    pub pieces: PieceChoice,
    /// Раскладка HUD.
    pub hud: crate::theme::HudLayout,
}

impl Default for RenderOptions {
    fn default() -> Self {
        RenderOptions {
            color: true,
            unicode: true,
            flip: false,
            theme: ThemeName::Cyber,
            palette: ThemeName::Cyber.palette(),
            size: BoardSize::Normal,
            pieces: PieceChoice::Auto,
            hud: crate::theme::HudLayout::Right,
        }
    }
}

impl RenderOptions {
    /// Итоговый стиль фигур. Без цвета всегда classic: иначе стороны
    /// неразличимы, ведь залитые глифы одинаковы.
    pub fn piece_style(&self) -> PieceStyle {
        if !self.color {
            return PieceStyle::Classic;
        }
        match self.pieces {
            PieceChoice::Auto => self.theme.default_pieces(),
            PieceChoice::Solid => PieceStyle::Solid,
            PieceChoice::Classic => PieceStyle::Classic,
            PieceChoice::Outline => PieceStyle::Outline,
        }
    }

    /// Подпись для HUD/настроек.
    pub fn pieces_label(&self) -> String {
        if !self.color {
            return match self.pieces {
                PieceChoice::Auto => "auto→classic".to_string(),
                other => format!("{}→classic", other.label()),
            };
        }
        match self.pieces {
            PieceChoice::Auto => format!("auto→{}", self.piece_style().label()),
            other => other.label().to_string(),
        }
    }
}

const WHITE_GLYPHS: [char; 6] = ['♙', '♘', '♗', '♖', '♕', '♔'];
const BLACK_GLYPHS: [char; 6] = ['♟', '♞', '♝', '♜', '♛', '♚'];
const DOT: char = '◆';

fn bg_code(rgb: Rgb) -> String {
    format!("\x1b[48;2;{};{};{}m", rgb.0, rgb.1, rgb.2)
}

fn fg_code(rgb: Rgb) -> String {
    format!("\x1b[38;2;{};{};{}m", rgb.0, rgb.1, rgb.2)
}

/// Смешать два цвета: `percent` — доля второго цвета.
pub fn blend(a: Rgb, b: Rgb, percent: u16) -> Rgb {
    let mix = |x: u8, y: u8| ((x as u16 * (100 - percent) + y as u16 * percent) / 100) as u8;
    (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

/// Мягко осветлить (`percent > 100`) или затемнить клетку.
fn shade(rgb: Rgb, percent: u16) -> Rgb {
    let scale = |x: u8| ((x as u16 * percent) / 100).min(255) as u8;
    (scale(rgb.0), scale(rgb.1), scale(rgb.2))
}

/// Строка с градиентом из палитры (каждый символ своим цветом).
fn neon_line(text: &str, opts: &RenderOptions) -> String {
    if !opts.color {
        return text.to_string();
    }
    let a = opts.palette.rule_a;
    let b = opts.palette.rule_b;
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let mut out = String::from("\x1b[1m");
    for (i, ch) in chars.into_iter().enumerate() {
        let t = if len <= 1 {
            0.0
        } else {
            i as f32 / (len - 1) as f32
        };
        let r = (a.0 as f32 + (b.0 as f32 - a.0 as f32) * t) as u8;
        let g = (a.1 as f32 + (b.1 as f32 - a.1 as f32) * t) as u8;
        let bl = (a.2 as f32 + (b.2 as f32 - a.2 as f32) * t) as u8;
        out.push_str(&fg_code((r, g, bl)));
        out.push(ch);
    }
    out.push_str("\x1b[0m");
    out
}

/// Глиф фигуры с учётом стиля.
pub fn piece_glyph(kind: PieceKind, color: Color, unicode: bool, style: PieceStyle) -> char {
    if !unicode {
        return if color == Color::White {
            kind.char().to_ascii_uppercase()
        } else {
            kind.char()
        };
    }
    match style {
        PieceStyle::Solid => BLACK_GLYPHS[kind.index()],
        PieceStyle::Classic => {
            if color == Color::White {
                WHITE_GLYPHS[kind.index()]
            } else {
                BLACK_GLYPHS[kind.index()]
            }
        }
        PieceStyle::Outline => WHITE_GLYPHS[kind.index()],
    }
}

fn glyph(piece: Piece, opts: &RenderOptions) -> char {
    piece_glyph(piece.kind, piece.color, opts.unicode, opts.piece_style())
}

/// Ширина строки доски вместе с координатами.
pub fn board_width(opts: &RenderOptions) -> usize {
    4 + opts.size.board_w() + 4
}

/// Заголовок с градиентом темы.
pub fn title_line(opts: &RenderOptions) -> String {
    let width = board_width(opts);
    let title = if opts.unicode {
        format!("▚▞ {} ▞▚", opts.theme.title())
    } else {
        format!("==[ {} ]==", opts.theme.title())
    };
    let rule_ch = if opts.unicode { '═' } else { '=' };
    let mut rule = String::from("  ");
    rule.push_str(&title);
    rule.push_str(
        &rule_ch
            .to_string()
            .repeat(width.saturating_sub(2 + title.chars().count())),
    );
    neon_line(&rule, opts)
}

/// Строки доски без заголовка: подписи файлов сверху/снизу и строки клеток.
/// Ровно `opts.size.board_h()` строк — удобно ставить рядом с HUD-панелью.
pub fn board_lines(
    pos: &Position,
    opts: &RenderOptions,
    last_move: Option<&Move>,
    selected: Option<Sq>,
    targets: &[Sq],
) -> Vec<String> {
    let p = &opts.palette;
    let cell_w = opts.size.cell_w();
    let cell_h = opts.size.cell_h();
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

    let mut lines = Vec::with_capacity(opts.size.board_h());
    lines.push(file_labels(&files, opts));

    for r in &ranks {
        for row in 0..cell_h {
            // Для 2 строк фигура в нижней, для 3 — в центральной.
            let piece_row = row == cell_h / 2;
            let mut line = String::new();

            if piece_row {
                if opts.color {
                    line.push_str(&fg_code(p.label_fg));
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
                line.push_str(&fg_code(p.label_fg));
            }
            line.push(bar);
            if opts.color {
                line.push_str("\x1b[0m");
            }

            for f in &files {
                let sq = make_sq(*f, *r);
                let is_light = (f + r) % 2 == 1;
                let mut background = if is_light { p.light_bg } else { p.dark_bg };
                // Трёхстрочные клетки получают лёгкий объём: верх светлее,
                // низ темнее. Двухстрочные остаются плоскими, без полос.
                if cell_h > 2 {
                    background = match row {
                        0 => shade(background, 112),
                        row if row == cell_h - 1 => shade(background, 86),
                        _ => background,
                    };
                }

                if let Some(mv) = last_move {
                    if mv.from == sq || mv.to == sq {
                        background = p.last_bg;
                    }
                }

                let piece = pos.squares[sq as usize];
                let is_target = targets.contains(&sq);

                // Цветная подложка под фигурой: светлый глиф на тёмном,
                // тёмный — на светлом (актуально для classic).
                if let Some(piece) = piece {
                    let glow = if piece.color == Color::White {
                        p.white_glow
                    } else {
                        p.black_glow
                    };
                    background = blend(background, glow, p.glow);
                }

                if is_target {
                    background = if piece.is_some() {
                        p.capture_bg
                    } else {
                        p.target_bg
                    };
                }
                if selected == Some(sq) {
                    background = p.sel_bg;
                }
                if check_sq == Some(sq) {
                    background = p.check_bg;
                }

                let foreground = match piece {
                    Some(_) if is_target => p.capture_fg,
                    Some(_) if check_sq == Some(sq) => p.check_fg,
                    Some(piece) if piece.color == Color::White => p.white_fg,
                    Some(_) => p.black_fg,
                    None => p.dot_fg,
                };

                let (content, foreground) = if piece_row {
                    let ch = match piece {
                        Some(piece) => glyph(piece, opts),
                        None if is_target => dot,
                        None => ' ',
                    };
                    (format!("{:^width$}", ch, width = cell_w), foreground)
                } else {
                    (" ".repeat(cell_w), foreground)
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
                line.push_str(&fg_code(p.label_right_fg));
                line.push_str("\x1b[1m");
            }
            line.push(bar);
            line.push(' ');
            if piece_row {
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
            out.push_str(&fg_code(opts.palette.label_fg));
            out.push_str("\x1b[1m");
        }
        out.push_str(&format!(
            "{:^width$}",
            (b'a' + *f as u8) as char,
            width = opts.size.cell_w()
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
