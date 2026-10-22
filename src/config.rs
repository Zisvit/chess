//! Конфиг `~/.config/chess/config`: простой `key = value` без зависимостей.
//!
//! Приоритет настроек: CLI > конфиг > дефолты темы. Цвета задаются в hex
//! (`#rrggbb` или `#rgb`) и хранятся как явные оверрайды поверх темы.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::render::RenderOptions;
use crate::theme::{
    format_hex, parse_hex, BoardSize, HudLayout, Palette, PieceChoice, Rgb, ThemeName,
};

/// Эффективные настройки + слой цветовых оверрайдов + путь к конфигу.
#[derive(Debug, Clone)]
pub struct Settings {
    pub opts: RenderOptions,
    /// Только явно заданные цвета: их и сохраняем, чтобы тема оставалась темой.
    pub overrides: BTreeMap<&'static str, Rgb>,
    pub path: PathBuf,
}

/// Результат загрузки: настройки и некритичные предупреждения.
#[derive(Debug)]
pub struct LoadOutcome {
    pub settings: Settings,
    pub warnings: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self::with_path(default_config_path())
    }
}

impl Settings {
    pub fn with_path(path: PathBuf) -> Self {
        Settings {
            opts: RenderOptions::default(),
            overrides: BTreeMap::new(),
            path,
        }
    }

    /// Загрузить конфиг: явный путь или стандартный XDG-путь.
    pub fn load(path: Option<&Path>) -> LoadOutcome {
        let explicit = path.is_some();
        let path = path
            .map(Path::to_path_buf)
            .unwrap_or_else(default_config_path);
        let mut settings = Settings::with_path(path.clone());
        let mut warnings = Vec::new();

        match fs::read_to_string(&path) {
            Ok(text) => settings.parse(&text, &mut warnings),
            Err(e) if e.kind() == io::ErrorKind::NotFound && !explicit => {}
            Err(e) => warnings.push(format!("{}: {e}", path.display())),
        }
        LoadOutcome { settings, warnings }
    }

    /// Разобрать текст конфига. Ошибочные строки не ломают запуск.
    fn parse(&mut self, text: &str, warnings: &mut Vec<String>) {
        let mut theme = self.opts.theme;
        for (idx, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                warnings.push(format!("строка {}: ожидается key = value", idx + 1));
                continue;
            };
            let key = key.trim().to_lowercase();
            let value = value.trim();
            if key.is_empty() || value.is_empty() {
                warnings.push(format!("строка {}: пустой ключ или значение", idx + 1));
                continue;
            }
            match key.as_str() {
                "theme" => match ThemeName::from_name(value) {
                    Some(t) => theme = t,
                    None => {
                        warnings.push(format!("строка {}: неизвестная тема «{value}»", idx + 1))
                    }
                },
                "size" => match BoardSize::from_name(value) {
                    Some(s) => self.opts.size = s,
                    None => {
                        warnings.push(format!("строка {}: неизвестный размер «{value}»", idx + 1))
                    }
                },
                "pieces" => match PieceChoice::from_name(value) {
                    Some(p) => self.opts.pieces = p,
                    None => warnings.push(format!(
                        "строка {}: неизвестный стиль фигур «{value}»",
                        idx + 1
                    )),
                },
                "hud" => match HudLayout::from_name(value) {
                    Some(h) => self.opts.hud = h,
                    None => warnings.push(format!(
                        "строка {}: неизвестная раскладка HUD «{value}»",
                        idx + 1
                    )),
                },
                "color" => match parse_bool(value) {
                    Some(v) => self.opts.color = v,
                    None => warnings.push(format!("строка {}: ожидается true/false", idx + 1)),
                },
                "unicode" => match parse_bool(value) {
                    Some(v) => self.opts.unicode = v,
                    None => warnings.push(format!("строка {}: ожидается true/false", idx + 1)),
                },
                "flip" => match parse_bool(value) {
                    Some(v) => self.opts.flip = v,
                    None => warnings.push(format!("строка {}: ожидается true/false", idx + 1)),
                },
                _ => {
                    if let Some(color_key) = Palette::key(&key) {
                        match parse_hex(value) {
                            Some(rgb) => {
                                self.overrides.insert(color_key, rgb);
                            }
                            None => warnings.push(format!(
                                "строка {}: цвет должен быть #rrggbb или #rgb",
                                idx + 1
                            )),
                        }
                    } else {
                        warnings.push(format!("строка {}: неизвестный ключ «{key}»", idx + 1));
                    }
                }
            }
        }

        self.set_theme(theme);
    }

    /// Сменить тему, сохранив цветовые оверрайды.
    pub fn set_theme(&mut self, theme: ThemeName) {
        self.opts.theme = theme;
        self.opts.palette = theme.palette();
        self.apply_overrides();
    }

    pub fn set_size(&mut self, size: BoardSize) {
        self.opts.size = size;
    }

    pub fn set_pieces(&mut self, pieces: PieceChoice) {
        self.opts.pieces = pieces;
    }

    pub fn set_hud(&mut self, hud: HudLayout) {
        self.opts.hud = hud;
    }

    /// Задать цвет и запомнить его как явный оверрайд.
    pub fn set_color(&mut self, key: &str, rgb: Rgb) -> Option<&'static str> {
        let key = Palette::key(key)?;
        self.overrides.insert(key, rgb);
        self.opts.palette.set(key, rgb);
        Some(key)
    }

    /// Сбросить пользовательские цвета и вернуться к палитре темы.
    pub fn reset_colors(&mut self) {
        self.overrides.clear();
        self.set_theme(self.opts.theme);
    }

    fn apply_overrides(&mut self) {
        for (key, rgb) in &self.overrides {
            self.opts.palette.set(key, *rgb);
        }
    }

    /// Записать текущие настройки. Цвета — только явные оверрайды.
    pub fn save(&self) -> io::Result<PathBuf> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let mut out = String::from(
            "# Конфигурация chess.\n\
             # Меняйте и перечитывайте: config reload\n\n",
        );
        out.push_str(&format!("theme = {}\n", self.opts.theme.label()));
        out.push_str(&format!("size = {}\n", self.opts.size.label()));
        out.push_str(&format!("pieces = {}\n", self.opts.pieces.label()));
        out.push_str(&format!("hud = {}\n", self.opts.hud.label()));
        out.push_str(&format!("color = {}\n", self.opts.color));
        out.push_str(&format!("unicode = {}\n", self.opts.unicode));
        out.push_str(&format!("flip = {}\n", self.opts.flip));

        if !self.overrides.is_empty() {
            out.push_str("\n# Цветовые оверрайды (hex)\n");
            for (key, rgb) in &self.overrides {
                out.push_str(&format!("{key} = {}\n", format_hex(*rgb)));
            }
        }
        fs::write(&self.path, out)?;
        Ok(self.path.clone())
    }

    /// Перечитать конфиг с тем же путём.
    pub fn reload(&mut self) -> Vec<String> {
        let outcome = Settings::load(Some(&self.path));
        self.opts = outcome.settings.opts;
        self.overrides = outcome.settings.overrides;
        outcome.warnings
    }
}

/// Стандартный путь: `$XDG_CONFIG_HOME/chess/config` или `~/.config/chess/config`.
pub fn default_config_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("chess").join("config");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home)
                .join(".config")
                .join("chess")
                .join("config");
        }
    }
    PathBuf::from("chess.conf")
}

fn parse_bool(text: &str) -> Option<bool> {
    match text.trim().to_lowercase().as_str() {
        "1" | "true" | "yes" | "on" | "да" | "вкл" => Some(true),
        "0" | "false" | "no" | "off" | "нет" | "выкл" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "chess-config-{}-{nanos}-{name}.conf",
            std::process::id()
        ))
    }

    #[test]
    fn конфиг_разбирает_тему_размер_и_цвет() {
        let mut s = Settings::with_path(temp_path("parse"));
        let mut w = Vec::new();
        s.parse(
            "theme = classic\nsize = grand\npieces = outline\nhud = below\n\
             color = false\nunicode = false\nflip = true\nlight_bg = #112233\n",
            &mut w,
        );
        assert!(w.is_empty(), "неожиданные предупреждения: {w:?}");
        assert_eq!(s.opts.theme, ThemeName::Classic);
        assert_eq!(s.opts.size, BoardSize::Grand);
        assert_eq!(s.opts.pieces, PieceChoice::Outline);
        assert_eq!(s.opts.hud, HudLayout::Below);
        assert!(!s.opts.color);
        assert!(!s.opts.unicode);
        assert!(s.opts.flip);
        assert_eq!(s.opts.palette.light_bg, (0x11, 0x22, 0x33));
        assert_eq!(s.overrides.len(), 1);
    }

    #[test]
    fn ошибочные_строки_дают_предупреждения_и_не_ломают_остальное() {
        let mut s = Settings::with_path(temp_path("bad"));
        let mut w = Vec::new();
        s.parse(
            "theme = nope\nsize = normal\nlight_bg = #zzzzzz\nunknown = 1\nbad line\n",
            &mut w,
        );
        assert_eq!(s.opts.size, BoardSize::Normal);
        assert_eq!(s.opts.theme, ThemeName::Cyber);
        assert!(w.len() >= 4, "должны быть предупреждения: {w:?}");
    }

    #[test]
    fn сохранение_пишет_только_явные_цвета() {
        let path = temp_path("save");
        let mut s = Settings::with_path(path.clone());
        s.set_theme(ThemeName::Nord);
        s.set_size(BoardSize::Compact);
        s.set_pieces(PieceChoice::Auto);
        s.set_hud(HudLayout::None);
        assert!(s.set_color("light_bg", (1, 2, 3)).is_some());
        s.save().expect("конфиг должен сохраняться");
        let text = fs::read_to_string(&path).expect("файл должен читаться");
        assert!(text.contains("theme = nord"));
        assert!(text.contains("size = compact"));
        assert!(text.contains("light_bg = #010203"));
        assert!(!text.contains("dark_bg ="), "не должно быть лишних цветов");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn сохранение_и_загрузка_возвращают_настройки() {
        let path = temp_path("roundtrip");
        let mut s = Settings::with_path(path.clone());
        s.set_theme(ThemeName::Amber);
        s.set_size(BoardSize::Grand);
        s.set_pieces(PieceChoice::Classic);
        s.set_hud(HudLayout::Below);
        s.set_color("panel_bg", (10, 20, 30));
        s.save().expect("конфиг должен сохраняться");

        let loaded = Settings::load(Some(&path)).settings;
        assert_eq!(loaded.opts.theme, ThemeName::Amber);
        assert_eq!(loaded.opts.size, BoardSize::Grand);
        assert_eq!(loaded.opts.pieces, PieceChoice::Classic);
        assert_eq!(loaded.opts.hud, HudLayout::Below);
        assert_eq!(loaded.opts.palette.panel_bg, (10, 20, 30));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn смена_темы_сохраняет_оверрайды() {
        let mut s = Settings::with_path(temp_path("override"));
        s.set_color("light_bg", (7, 8, 9));
        s.set_theme(ThemeName::Matrix);
        assert_eq!(s.opts.palette.light_bg, (7, 8, 9));
        s.reset_colors();
        assert_eq!(
            s.opts.palette.light_bg,
            ThemeName::Matrix.palette().light_bg
        );
        assert!(s.overrides.is_empty());
    }
}
