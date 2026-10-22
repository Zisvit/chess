//! Темы, палитры и параметры интерфейса.
//!
//! Все настройки внешнего вида собраны здесь, чтобы рендер и конфиг не
//! зависели от разрозненных глобальных констант.

/// Цвет в формате RGB.
pub type Rgb = (u8, u8, u8);

/// Палитра интерфейса. Копируется в [`crate::render::RenderOptions`],
/// поэтому обязана оставаться `Copy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    // Доска.
    pub light_bg: Rgb,
    pub dark_bg: Rgb,
    pub last_bg: Rgb,
    pub sel_bg: Rgb,
    pub check_bg: Rgb,
    pub target_bg: Rgb,
    pub capture_bg: Rgb,

    // Фигуры и подсказки.
    pub white_fg: Rgb,
    pub black_fg: Rgb,
    pub white_glow: Rgb,
    pub black_glow: Rgb,
    pub check_fg: Rgb,
    pub dot_fg: Rgb,
    pub capture_fg: Rgb,

    // Координаты и заголовок.
    pub label_fg: Rgb,
    pub label_right_fg: Rgb,
    pub rule_a: Rgb,
    pub rule_b: Rgb,

    // HUD.
    pub panel_bg: Rgb,
    pub panel_border: Rgb,
    pub panel_accent: Rgb,
    pub hud_text: Rgb,
    pub hud_dim: Rgb,
    pub hud_green: Rgb,
    pub hud_red: Rgb,
    pub hud_white: Rgb,
    pub hud_black: Rgb,

    /// Сила свечения под фигурой, 0..=100.
    pub glow: u16,
}

impl Palette {
    /// Имена цветовых ключей для конфига и команды `colors`.
    pub const COLORS: [&'static str; 27] = [
        "light_bg",
        "dark_bg",
        "last_bg",
        "sel_bg",
        "check_bg",
        "target_bg",
        "capture_bg",
        "white_fg",
        "black_fg",
        "white_glow",
        "black_glow",
        "check_fg",
        "dot_fg",
        "capture_fg",
        "label_fg",
        "label_right_fg",
        "rule_a",
        "rule_b",
        "panel_bg",
        "panel_border",
        "panel_accent",
        "hud_text",
        "hud_dim",
        "hud_green",
        "hud_red",
        "hud_white",
        "hud_black",
    ];

    /// Каноническое имя ключа (регистр не важен).
    pub fn key(name: &str) -> Option<&'static str> {
        let lower = name.trim().to_lowercase();
        Self::COLORS.iter().copied().find(|k| *k == lower)
    }

    /// Прочитать цвет по ключу.
    pub fn get(&self, key: &str) -> Option<Rgb> {
        Some(match Self::key(key)? {
            "light_bg" => self.light_bg,
            "dark_bg" => self.dark_bg,
            "last_bg" => self.last_bg,
            "sel_bg" => self.sel_bg,
            "check_bg" => self.check_bg,
            "target_bg" => self.target_bg,
            "capture_bg" => self.capture_bg,
            "white_fg" => self.white_fg,
            "black_fg" => self.black_fg,
            "white_glow" => self.white_glow,
            "black_glow" => self.black_glow,
            "check_fg" => self.check_fg,
            "dot_fg" => self.dot_fg,
            "capture_fg" => self.capture_fg,
            "label_fg" => self.label_fg,
            "label_right_fg" => self.label_right_fg,
            "rule_a" => self.rule_a,
            "rule_b" => self.rule_b,
            "panel_bg" => self.panel_bg,
            "panel_border" => self.panel_border,
            "panel_accent" => self.panel_accent,
            "hud_text" => self.hud_text,
            "hud_dim" => self.hud_dim,
            "hud_green" => self.hud_green,
            "hud_red" => self.hud_red,
            "hud_white" => self.hud_white,
            "hud_black" => self.hud_black,
            _ => return None,
        })
    }

    /// Записать цвет по ключу. Возвращает `false`, если ключ неизвестен.
    pub fn set(&mut self, key: &str, rgb: Rgb) -> bool {
        match Self::key(key) {
            Some("light_bg") => self.light_bg = rgb,
            Some("dark_bg") => self.dark_bg = rgb,
            Some("last_bg") => self.last_bg = rgb,
            Some("sel_bg") => self.sel_bg = rgb,
            Some("check_bg") => self.check_bg = rgb,
            Some("target_bg") => self.target_bg = rgb,
            Some("capture_bg") => self.capture_bg = rgb,
            Some("white_fg") => self.white_fg = rgb,
            Some("black_fg") => self.black_fg = rgb,
            Some("white_glow") => self.white_glow = rgb,
            Some("black_glow") => self.black_glow = rgb,
            Some("check_fg") => self.check_fg = rgb,
            Some("dot_fg") => self.dot_fg = rgb,
            Some("capture_fg") => self.capture_fg = rgb,
            Some("label_fg") => self.label_fg = rgb,
            Some("label_right_fg") => self.label_right_fg = rgb,
            Some("rule_a") => self.rule_a = rgb,
            Some("rule_b") => self.rule_b = rgb,
            Some("panel_bg") => self.panel_bg = rgb,
            Some("panel_border") => self.panel_border = rgb,
            Some("panel_accent") => self.panel_accent = rgb,
            Some("hud_text") => self.hud_text = rgb,
            Some("hud_dim") => self.hud_dim = rgb,
            Some("hud_green") => self.hud_green = rgb,
            Some("hud_red") => self.hud_red = rgb,
            Some("hud_white") => self.hud_white = rgb,
            Some("hud_black") => self.hud_black = rgb,
            _ => return false,
        }
        true
    }
}

/// Разобрать `#RRGGBB`, `#RGB` (можно без `#` или с `0x`).
pub fn parse_hex(text: &str) -> Option<Rgb> {
    let raw = text.trim();
    let raw = raw
        .strip_prefix('#')
        .or_else(|| raw.strip_prefix("0x"))
        .or_else(|| raw.strip_prefix("0X"))
        .unwrap_or(raw);
    let digits: Vec<u8> = raw
        .chars()
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect::<Option<Vec<u8>>>()?;
    let (r, g, b) = match digits.len() {
        3 => (digits[0] * 17, digits[1] * 17, digits[2] * 17),
        6 => (
            digits[0] * 16 + digits[1],
            digits[2] * 16 + digits[3],
            digits[4] * 16 + digits[5],
        ),
        _ => return None,
    };
    Some((r, g, b))
}

/// Цвет в `#rrggbb` — для сохранения конфига.
pub fn format_hex(rgb: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb.0, rgb.1, rgb.2)
}

/// Готовая тема.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeName {
    Cyber,
    Classic,
    Nord,
    Matrix,
    Amber,
    Mono,
}

impl ThemeName {
    pub const ALL: [ThemeName; 6] = [
        ThemeName::Cyber,
        ThemeName::Classic,
        ThemeName::Nord,
        ThemeName::Matrix,
        ThemeName::Amber,
        ThemeName::Mono,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeName::Cyber => "cyber",
            ThemeName::Classic => "classic",
            ThemeName::Nord => "nord",
            ThemeName::Matrix => "matrix",
            ThemeName::Amber => "amber",
            ThemeName::Mono => "mono",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            ThemeName::Cyber => "CYBER CHESS",
            ThemeName::Classic => "CLASSIC CHESS",
            ThemeName::Nord => "NORD CHESS",
            ThemeName::Matrix => "MATRIX CHESS",
            ThemeName::Amber => "AMBER CHESS",
            ThemeName::Mono => "MONO CHESS",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ThemeName::Cyber => "неон 2077",
            ThemeName::Classic => "дерево и крем",
            ThemeName::Nord => "северный минимализм",
            ThemeName::Matrix => "цифровой дождь",
            ThemeName::Amber => "янтарный ретро-терминал",
            ThemeName::Mono => "графит без цвета",
        }
    }

    pub fn from_name(text: &str) -> Option<ThemeName> {
        match text.trim().to_lowercase().as_str() {
            "cyber" | "кибер" | "неон" | "neon" => Some(ThemeName::Cyber),
            "classic" | "классика" | "дерево" | "wood" => Some(ThemeName::Classic),
            "nord" | "норд" => Some(ThemeName::Nord),
            "matrix" | "матрица" | "green" => Some(ThemeName::Matrix),
            "amber" | "янтарь" | "ретро" | "retro" => Some(ThemeName::Amber),
            "mono" | "моно" | "графит" | "graphite" => Some(ThemeName::Mono),
            _ => None,
        }
    }

    /// Стиль фигур, который тема выбирает в режиме `auto`.
    pub fn default_pieces(self) -> PieceStyle {
        match self {
            ThemeName::Classic => PieceStyle::Classic,
            _ => PieceStyle::Solid,
        }
    }

    /// Четыре свотча для списка тем.
    pub fn swatches(self) -> [Rgb; 4] {
        let p = self.palette();
        [p.light_bg, p.dark_bg, p.white_fg, p.black_fg]
    }

    pub fn palette(self) -> Palette {
        match self {
            ThemeName::Cyber => CYBER,
            ThemeName::Classic => CLASSIC,
            ThemeName::Nord => NORD,
            ThemeName::Matrix => MATRIX,
            ThemeName::Amber => AMBER,
            ThemeName::Mono => MONO,
        }
    }
}

// --- Палитры -------------------------------------------------------------

const CYBER: Palette = Palette {
    light_bg: (32, 22, 58),
    dark_bg: (12, 8, 24),
    last_bg: (96, 52, 8),
    sel_bg: (0, 70, 84),
    check_bg: (120, 16, 42),
    target_bg: (8, 48, 34),
    capture_bg: (80, 12, 30),
    white_fg: (210, 255, 255),
    black_fg: (255, 70, 225),
    white_glow: (0, 70, 95),
    black_glow: (90, 0, 80),
    check_fg: (255, 255, 255),
    dot_fg: (57, 255, 136),
    capture_fg: (255, 88, 110),
    label_fg: (0, 210, 235),
    label_right_fg: (255, 70, 200),
    rule_a: (0, 240, 255),
    rule_b: (255, 43, 214),
    panel_bg: (16, 7, 30),
    panel_border: (0, 190, 220),
    panel_accent: (255, 70, 200),
    hud_text: (220, 200, 255),
    hud_dim: (120, 95, 155),
    hud_green: (57, 255, 136),
    hud_red: (255, 80, 110),
    hud_white: (0, 244, 255),
    hud_black: (255, 46, 214),
    glow: 32,
};

const CLASSIC: Palette = Palette {
    light_bg: (224, 202, 162),
    dark_bg: (150, 102, 62),
    last_bg: (214, 168, 74),
    sel_bg: (96, 150, 116),
    check_bg: (170, 44, 44),
    target_bg: (110, 156, 92),
    capture_bg: (160, 66, 54),
    white_fg: (252, 250, 242),
    black_fg: (36, 24, 18),
    white_glow: (90, 66, 40),
    black_glow: (236, 220, 184),
    check_fg: (255, 255, 255),
    dot_fg: (74, 110, 58),
    capture_fg: (180, 60, 46),
    label_fg: (92, 58, 30),
    label_right_fg: (120, 80, 44),
    rule_a: (184, 134, 68),
    rule_b: (112, 66, 36),
    panel_bg: (44, 30, 20),
    panel_border: (176, 132, 80),
    panel_accent: (232, 190, 120),
    hud_text: (238, 224, 200),
    hud_dim: (160, 136, 104),
    hud_green: (132, 184, 116),
    hud_red: (226, 104, 86),
    hud_white: (252, 244, 226),
    hud_black: (196, 150, 104),
    glow: 38,
};

const NORD: Palette = Palette {
    light_bg: (76, 86, 106),
    dark_bg: (46, 52, 64),
    last_bg: (110, 96, 60),
    sel_bg: (72, 112, 124),
    check_bg: (140, 54, 66),
    target_bg: (68, 104, 86),
    capture_bg: (120, 64, 76),
    white_fg: (236, 239, 244),
    black_fg: (191, 97, 106),
    white_glow: (30, 38, 52),
    black_glow: (70, 34, 44),
    check_fg: (255, 255, 255),
    dot_fg: (136, 192, 208),
    capture_fg: (208, 135, 112),
    label_fg: (136, 192, 208),
    label_right_fg: (180, 142, 173),
    rule_a: (136, 192, 208),
    rule_b: (180, 142, 173),
    panel_bg: (32, 38, 50),
    panel_border: (94, 129, 172),
    panel_accent: (180, 142, 173),
    hud_text: (216, 222, 233),
    hud_dim: (110, 122, 140),
    hud_green: (163, 190, 140),
    hud_red: (191, 97, 106),
    hud_white: (236, 239, 244),
    hud_black: (191, 97, 106),
    glow: 30,
};

const MATRIX: Palette = Palette {
    light_bg: (10, 42, 20),
    dark_bg: (2, 14, 8),
    last_bg: (28, 70, 30),
    sel_bg: (0, 70, 45),
    check_bg: (110, 20, 24),
    target_bg: (8, 56, 30),
    capture_bg: (80, 16, 20),
    white_fg: (190, 255, 205),
    black_fg: (57, 255, 136),
    white_glow: (0, 40, 20),
    black_glow: (0, 60, 30),
    check_fg: (255, 255, 255),
    dot_fg: (57, 255, 136),
    capture_fg: (255, 80, 90),
    label_fg: (57, 255, 136),
    label_right_fg: (160, 255, 190),
    rule_a: (0, 255, 120),
    rule_b: (180, 255, 200),
    panel_bg: (3, 18, 9),
    panel_border: (20, 160, 70),
    panel_accent: (57, 255, 136),
    hud_text: (150, 255, 180),
    hud_dim: (70, 140, 90),
    hud_green: (57, 255, 136),
    hud_red: (255, 80, 90),
    hud_white: (190, 255, 205),
    hud_black: (57, 255, 136),
    glow: 34,
};

const AMBER: Palette = Palette {
    light_bg: (66, 44, 12),
    dark_bg: (24, 14, 4),
    last_bg: (120, 76, 10),
    sel_bg: (40, 70, 60),
    check_bg: (130, 30, 20),
    target_bg: (80, 56, 12),
    capture_bg: (110, 40, 16),
    white_fg: (255, 214, 130),
    black_fg: (255, 140, 20),
    white_glow: (80, 50, 8),
    black_glow: (90, 40, 0),
    check_fg: (255, 240, 200),
    dot_fg: (255, 176, 40),
    capture_fg: (255, 96, 40),
    label_fg: (255, 176, 40),
    label_right_fg: (255, 120, 20),
    rule_a: (255, 196, 80),
    rule_b: (255, 110, 10),
    panel_bg: (28, 16, 4),
    panel_border: (200, 130, 30),
    panel_accent: (255, 176, 40),
    hud_text: (255, 224, 150),
    hud_dim: (160, 120, 60),
    hud_green: (180, 220, 100),
    hud_red: (255, 90, 50),
    hud_white: (255, 224, 150),
    hud_black: (255, 140, 20),
    glow: 32,
};

const MONO: Palette = Palette {
    light_bg: (70, 70, 70),
    dark_bg: (30, 30, 30),
    last_bg: (90, 90, 90),
    sel_bg: (58, 86, 90),
    check_bg: (120, 50, 50),
    target_bg: (55, 75, 55),
    capture_bg: (90, 50, 50),
    white_fg: (245, 245, 245),
    black_fg: (150, 150, 150),
    white_glow: (30, 30, 30),
    black_glow: (90, 90, 90),
    check_fg: (255, 255, 255),
    dot_fg: (180, 180, 180),
    capture_fg: (230, 120, 120),
    label_fg: (190, 190, 190),
    label_right_fg: (140, 140, 140),
    rule_a: (240, 240, 240),
    rule_b: (110, 110, 110),
    panel_bg: (26, 26, 26),
    panel_border: (120, 120, 120),
    panel_accent: (220, 220, 220),
    hud_text: (225, 225, 225),
    hud_dim: (130, 130, 130),
    hud_green: (170, 210, 170),
    hud_red: (230, 120, 120),
    hud_white: (245, 245, 245),
    hud_black: (150, 150, 150),
    glow: 26,
};

/// Пресет размера клетки.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardSize {
    /// 3×2 — фигуры крупнее, доска уже.
    Compact,
    /// 4×2 — баланс (по умолчанию).
    Normal,
    /// 5×3 — большое поле.
    Grand,
}

impl BoardSize {
    pub const ALL: [BoardSize; 3] = [BoardSize::Compact, BoardSize::Normal, BoardSize::Grand];

    pub fn label(self) -> &'static str {
        match self {
            BoardSize::Compact => "compact",
            BoardSize::Normal => "normal",
            BoardSize::Grand => "grand",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            BoardSize::Compact => "3×2, фигуры крупнее",
            BoardSize::Normal => "4×2, баланс",
            BoardSize::Grand => "5×3, большое поле",
        }
    }

    pub fn cell_w(self) -> usize {
        match self {
            BoardSize::Compact => 3,
            BoardSize::Normal => 4,
            BoardSize::Grand => 5,
        }
    }

    pub fn cell_h(self) -> usize {
        match self {
            BoardSize::Compact => 2,
            BoardSize::Normal => 2,
            BoardSize::Grand => 3,
        }
    }

    /// Ширина только клеток.
    pub fn board_w(self) -> usize {
        8 * self.cell_w()
    }

    /// Высота доски вместе с подписями файлов.
    pub fn board_h(self) -> usize {
        8 * self.cell_h() + 2
    }

    pub fn cells_label(self) -> String {
        format!("{}×{}", self.cell_w(), self.cell_h())
    }

    pub fn from_name(text: &str) -> Option<BoardSize> {
        match text.trim().to_lowercase().as_str() {
            "compact" | "компакт" | "малый" | "mini" | "small" => {
                Some(BoardSize::Compact)
            }
            "normal" | "обычный" | "норма" | "standard" | "medium" => {
                Some(BoardSize::Normal)
            }
            "grand" | "большой" | "крупный" | "large" | "big" => {
                Some(BoardSize::Grand)
            }
            _ => None,
        }
    }
}

/// Конкретный стиль начертания фигур.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceStyle {
    /// Залитые глифы; сторону различает цвет.
    Solid,
    /// Белые контурные, чёрные залитые.
    Classic,
    /// Оба цвета контурные.
    Outline,
}

impl PieceStyle {
    pub fn label(self) -> &'static str {
        match self {
            PieceStyle::Solid => "solid",
            PieceStyle::Classic => "classic",
            PieceStyle::Outline => "outline",
        }
    }
}

/// Выбор стиля фигур: `auto` берёт стиль из темы.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceChoice {
    Auto,
    Solid,
    Classic,
    Outline,
}

impl PieceChoice {
    pub const ALL: [PieceChoice; 4] = [
        PieceChoice::Auto,
        PieceChoice::Solid,
        PieceChoice::Classic,
        PieceChoice::Outline,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PieceChoice::Auto => "auto",
            PieceChoice::Solid => "solid",
            PieceChoice::Classic => "classic",
            PieceChoice::Outline => "outline",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            PieceChoice::Auto => "по теме",
            PieceChoice::Solid => "залитые",
            PieceChoice::Classic => "белые контурные, чёрные залитые",
            PieceChoice::Outline => "оба контурные",
        }
    }

    pub fn from_name(text: &str) -> Option<PieceChoice> {
        match text.trim().to_lowercase().as_str() {
            "auto" | "авто" => Some(PieceChoice::Auto),
            "solid" | "залитые" | "filled" => Some(PieceChoice::Solid),
            "classic" | "классика" => Some(PieceChoice::Classic),
            "outline" | "контурные" | "контур" => Some(PieceChoice::Outline),
            _ => None,
        }
    }
}

/// Раскладка HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudLayout {
    /// Панель справа от доски.
    Right,
    /// Горизонтальный дашборд под доской.
    Below,
    /// Только доска и статус-строка.
    None,
}

impl HudLayout {
    pub const ALL: [HudLayout; 3] = [HudLayout::Right, HudLayout::Below, HudLayout::None];

    pub fn label(self) -> &'static str {
        match self {
            HudLayout::Right => "right",
            HudLayout::Below => "below",
            HudLayout::None => "none",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            HudLayout::Right => "панель справа",
            HudLayout::Below => "дашборд снизу",
            HudLayout::None => "только доска",
        }
    }

    pub fn from_name(text: &str) -> Option<HudLayout> {
        match text.trim().to_lowercase().as_str() {
            "right" | "справа" | "side" => Some(HudLayout::Right),
            "below" | "снизу" | "bottom" | "under" => Some(HudLayout::Below),
            "none" | "нет" | "скрыт" | "hidden" | "off" => Some(HudLayout::None),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_парсится_в_оба_формата() {
        assert_eq!(parse_hex("#ff00aa"), Some((255, 0, 170)));
        assert_eq!(parse_hex("#f0a"), Some((255, 0, 170)));
        assert_eq!(parse_hex("0x102030"), Some((16, 32, 48)));
        assert_eq!(parse_hex("102030"), Some((16, 32, 48)));
        assert_eq!(parse_hex("#xyz"), None);
        assert_eq!(parse_hex("#12345"), None);
    }

    #[test]
    fn hex_форматируется_обратно() {
        assert_eq!(format_hex((1, 2, 3)), "#010203");
        assert_eq!(format_hex((255, 128, 0)), "#ff8000");
    }

    #[test]
    fn темы_имеют_уникальные_имена_и_палитры() {
        for (i, a) in ThemeName::ALL.iter().enumerate() {
            for b in ThemeName::ALL.iter().skip(i + 1) {
                assert_ne!(a.label(), b.label());
                assert_ne!(a.palette(), b.palette());
            }
            assert_eq!(ThemeName::from_name(a.label()), Some(*a));
            assert_eq!(a.swatches().len(), 4);
        }
    }

    #[test]
    fn размеры_дают_ожидаемую_геометрию() {
        assert_eq!(
            (BoardSize::Compact.cell_w(), BoardSize::Compact.cell_h()),
            (3, 2)
        );
        assert_eq!(
            (BoardSize::Normal.cell_w(), BoardSize::Normal.cell_h()),
            (4, 2)
        );
        assert_eq!(
            (BoardSize::Grand.cell_w(), BoardSize::Grand.cell_h()),
            (5, 3)
        );
        assert_eq!(BoardSize::Compact.board_h(), 18);
        assert_eq!(BoardSize::Normal.board_h(), 18);
        assert_eq!(BoardSize::Grand.board_h(), 26);
    }

    #[test]
    fn цветовые_ключи_читаются_и_пишутся() {
        let mut p = ThemeName::Cyber.palette();
        let old = p.light_bg;
        assert!(p.set("light_bg", (1, 2, 3)));
        assert_eq!(p.get("light_bg"), Some((1, 2, 3)));
        assert_ne!(old, p.light_bg);
        assert!(!p.set("nope", (0, 0, 0)));
        assert_eq!(Palette::COLORS.len(), 27);
    }
}
