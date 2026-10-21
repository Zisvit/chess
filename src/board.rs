//! Доска 0x88: фигуры, квадраты, FEN.

/// Цвет стороны.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Color {
    White,
    Black,
}

impl Color {
    pub fn opposite(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }

    /// 0 — белые, 1 — чёрные (для индексации таблиц).
    pub fn index(self) -> usize {
        match self {
            Color::White => 0,
            Color::Black => 1,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Color::White => "белые",
            Color::Black => "чёрные",
        }
    }
}

/// Тип фигуры.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum PieceKind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl PieceKind {
    pub fn from_char(c: char) -> Option<PieceKind> {
        match c.to_ascii_lowercase() {
            'p' => Some(PieceKind::Pawn),
            'n' => Some(PieceKind::Knight),
            'b' => Some(PieceKind::Bishop),
            'r' => Some(PieceKind::Rook),
            'q' => Some(PieceKind::Queen),
            'k' => Some(PieceKind::King),
            _ => None,
        }
    }

    /// Буква фигуры в нижнем регистре (как в FEN для чёрных).
    pub fn char(self) -> char {
        match self {
            PieceKind::Pawn => 'p',
            PieceKind::Knight => 'n',
            PieceKind::Bishop => 'b',
            PieceKind::Rook => 'r',
            PieceKind::Queen => 'q',
            PieceKind::King => 'k',
        }
    }

    /// Материальная ценность в цент Pawn'ах.
    pub fn value(self) -> i32 {
        match self {
            PieceKind::Pawn => 100,
            PieceKind::Knight => 320,
            PieceKind::Bishop => 330,
            PieceKind::Rook => 500,
            PieceKind::Queen => 900,
            PieceKind::King => 0,
        }
    }

    /// 0..5 — индекс в таблицах фигур.
    pub fn index(self) -> usize {
        match self {
            PieceKind::Pawn => 0,
            PieceKind::Knight => 1,
            PieceKind::Bishop => 2,
            PieceKind::Rook => 3,
            PieceKind::Queen => 4,
            PieceKind::King => 5,
        }
    }

    /// Все варианты превращения (без короля).
    pub fn promotions() -> [PieceKind; 4] {
        [
            PieceKind::Queen,
            PieceKind::Rook,
            PieceKind::Bishop,
            PieceKind::Knight,
        ]
    }
}

/// Фигура: тип + цвет.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Piece {
    pub kind: PieceKind,
    pub color: Color,
}

/// Индекс квадрата в 0x88 (0..=127).
pub type Sq = u8;

/// Несуществующий квадрат.
pub const NO_SQ: Sq = 0x88;

/// Право рокировки: король в короля.
pub const CASTLE_WK: u8 = 1;
/// Право рокировки: король в ферзя.
pub const CASTLE_WQ: u8 = 2;
/// Право рокировки: чёрный король в короля.
pub const CASTLE_BK: u8 = 4;
/// Право рокировки: чёрный король в ферзя.
pub const CASTLE_BQ: u8 = 8;

/// Квадрат по файлу (0=a..7=h) и рангу (0=1..7=8).
#[inline]
pub const fn make_sq(file: usize, rank: usize) -> Sq {
    (rank * 16 + file) as Sq
}

/// Файл квадрата (0=a..7=h).
#[inline]
pub const fn file_of(sq: Sq) -> usize {
    (sq & 7) as usize
}

/// Ранг квадрата (0=1-й..7=8-й).
#[inline]
pub const fn rank_of(sq: Sq) -> usize {
    (sq >> 4) as usize
}

/// Квадрат на доске? (проверка 0x88 по битовой маске).
#[inline]
pub const fn on_board(sq: i32) -> bool {
    sq & 0x88 == 0
}

/// Имя квадрата в нотации: «e4».
pub fn sq_name(sq: Sq) -> String {
    let file = (b'a' + file_of(sq) as u8) as char;
    let rank = rank_of(sq) + 1;
    format!("{file}{rank}")
}

/// Позиция: доска плюс состояние партии.
#[derive(Clone, Debug)]
pub struct Position {
    /// 0x88-массив: `None` — пусто.
    pub squares: [Option<Piece>; 128],
    /// Чей ход.
    pub turn: Color,
    /// Права рокировки (биты CASTLE_*).
    pub castling: u8,
    /// Поле en passant (квадрат, куда можно взять пешкой).
    pub ep: Option<Sq>,
    /// Полуходов без взятия/хода пешки (для правила 50 ходов).
    pub halfmove: u32,
    /// Номер хода (начинается с 1).
    pub fullmove: u32,
}

impl Default for Position {
    fn default() -> Self {
        Position::empty()
    }
}

impl Position {
    /// Пустая позиция без фигур.
    pub fn empty() -> Position {
        Position {
            squares: [None; 128],
            turn: Color::White,
            castling: 0,
            ep: None,
            halfmove: 0,
            fullmove: 1,
        }
    }

    /// Стартовая позиция.
    pub fn start() -> Position {
        Position::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")
            .expect("стартовая позиция всегда корректна")
    }

    /// Разбор FEN.
    pub fn from_fen(fen: &str) -> Result<Position, String> {
        let mut parts = fen.split_whitespace();
        let placement = parts.next().ok_or("FEN: нет расстановки")?;
        let turn = parts.next().unwrap_or("w");
        let castling = parts.next().unwrap_or("-");
        let ep = parts.next().unwrap_or("-");
        let halfmove = parts.next().unwrap_or("0");
        let fullmove = parts.next().unwrap_or("1");

        let mut pos = Position::empty();
        let mut rank: i32 = 7;
        let mut file: i32 = 0;
        for ch in placement.chars() {
            match ch {
                '/' => {
                    if file != 8 {
                        return Err(format!("FEN: неверный ранг в расстановке «{placement}»"));
                    }
                    rank -= 1;
                    file = 0;
                    if rank < 0 {
                        return Err(format!("FEN: слишком много рангов в «{placement}»"));
                    }
                }
                '1'..='8' => {
                    file += ch as i32 - '0' as i32;
                    if file > 8 {
                        return Err(format!("FEN: ранг переполнен в «{placement}»"));
                    }
                }
                c => {
                    let kind = PieceKind::from_char(c)
                        .ok_or_else(|| format!("FEN: неизвестная фигура «{c}»"))?;
                    let color = if c.is_ascii_uppercase() {
                        Color::White
                    } else {
                        Color::Black
                    };
                    if file > 7 {
                        return Err(format!("FEN: ранг переполнен в «{placement}»"));
                    }
                    pos.squares[make_sq(file as usize, rank as usize) as usize] =
                        Some(Piece { kind, color });
                    file += 1;
                }
            }
        }
        if rank != 0 || file != 8 {
            return Err(format!("FEN: расстановка «{placement}» не из 8 рангов"));
        }

        pos.turn = match turn {
            "w" | "W" => Color::White,
            "b" | "B" => Color::Black,
            other => return Err(format!("FEN: неверная сторона «{other}»")),
        };

        pos.castling = 0;
        for c in castling.chars() {
            pos.castling |= match c {
                'K' => CASTLE_WK,
                'Q' => CASTLE_WQ,
                'k' => CASTLE_BK,
                'q' => CASTLE_BQ,
                '-' => 0,
                other => return Err(format!("FEN: неверный символ рокировки «{other}»")),
            };
        }

        pos.ep = if ep == "-" {
            None
        } else {
            let bytes = ep.as_bytes();
            if bytes.len() != 2 || !bytes[0].is_ascii_lowercase() || !bytes[1].is_ascii_digit() {
                return Err(format!("FEN: неверное поле en passant «{ep}»"));
            }
            let f = (bytes[0] - b'a') as usize;
            let r = (bytes[1] - b'1') as usize;
            Some(make_sq(f, r))
        };

        pos.halfmove = halfmove.parse().unwrap_or(0);
        pos.fullmove = fullmove.parse().unwrap_or(1);
        Ok(pos)
    }

    /// Сериализация в FEN.
    pub fn to_fen(&self) -> String {
        let mut s = String::new();
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                match self.squares[make_sq(file, rank) as usize] {
                    Some(p) => {
                        if empty > 0 {
                            s.push_str(&empty.to_string());
                            empty = 0;
                        }
                        let c = p.kind.char();
                        s.push(if p.color == Color::White {
                            c.to_ascii_uppercase()
                        } else {
                            c
                        });
                    }
                    None => empty += 1,
                }
            }
            if empty > 0 {
                s.push_str(&empty.to_string());
            }
            if rank > 0 {
                s.push('/');
            }
        }
        s.push(' ');
        s.push(if self.turn == Color::White { 'w' } else { 'b' });
        s.push(' ');
        let mut c = String::new();
        if self.castling & CASTLE_WK != 0 {
            c.push('K');
        }
        if self.castling & CASTLE_WQ != 0 {
            c.push('Q');
        }
        if self.castling & CASTLE_BK != 0 {
            c.push('k');
        }
        if self.castling & CASTLE_BQ != 0 {
            c.push('q');
        }
        if c.is_empty() {
            c.push('-');
        }
        s.push_str(&c);
        s.push(' ');
        match self.ep {
            Some(sq) => s.push_str(&sq_name(sq)),
            None => s.push('-'),
        };
        s.push_str(&format!(" {} {}", self.halfmove, self.fullmove));
        s
    }

    /// Фигура на квадрате.
    pub fn piece_at(&self, sq: Sq) -> Option<Piece> {
        self.squares[sq as usize]
    }

    /// Все фигуры на доске: (квадрат, фигура).
    pub fn pieces(&self) -> Vec<(Sq, Piece)> {
        let mut out = Vec::with_capacity(32);
        for rank in 0..8 {
            for file in 0..8 {
                let sq = make_sq(file, rank);
                if let Some(p) = self.squares[sq as usize] {
                    out.push((sq, p));
                }
            }
        }
        out
    }
}
