//! Меню выбора режима в интерфейсе.

use std::io::Cursor;

use chess::board::{Color, Position};
use chess::render::RenderOptions;
use chess::ui::{choose_mode_from, Mode};

fn menu(input: &str) -> (Mode, u8) {
    let mut cursor = Cursor::new(input.as_bytes());
    choose_mode_from(&mut cursor, &RenderOptions::default(), &Position::start())
        .expect("меню не должно падать на корректном вводе")
}

#[test]
fn по_умолчанию_белые_против_ии() {
    assert_eq!(
        menu("\n\n"),
        (
            Mode::VsAi {
                human_color: Color::White
            },
            2
        )
    );
}

#[test]
fn чёрные_против_ии_и_уровень_1() {
    assert_eq!(
        menu("2\n1\n"),
        (
            Mode::VsAi {
                human_color: Color::Black
            },
            1
        )
    );
}

#[test]
fn ии_против_ии_и_уровень_3() {
    assert_eq!(menu("3\n3\n"), (Mode::AiVsAi, 3));
}

#[test]
fn двое_без_вопроса_о_сложности() {
    assert_eq!(menu("4\n"), (Mode::TwoHumans, 2));
}

#[test]
fn конец_ввода_даёт_режим_по_умолчанию() {
    assert_eq!(
        menu(""),
        (
            Mode::VsAi {
                human_color: Color::White
            },
            2
        )
    );
}
