//! Меню выбора режима в интерфейсе.

use std::io::Cursor;

use chess::board::{Color, PieceKind, Position};
use chess::render::RenderOptions;
use chess::san::parse_move;
use chess::ui::{captured_pieces, choose_mode_from, render_state, Game, Mode};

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

#[test]
fn захваченные_фигуры_учитываются() {
    let mut game = Game::new(Position::start());
    for san in ["e4", "d5", "exd5"] {
        let mv = parse_move(&game.pos, san).expect("ход должен разбираться");
        game.play(mv);
    }
    let (by_white, by_black) = captured_pieces(&game);
    assert_eq!(by_white, vec![PieceKind::Pawn]);
    assert!(by_black.is_empty());
}

#[test]
fn превращение_не_считается_взятием() {
    let pos =
        Position::from_fen("8/P7/8/8/8/8/8/K6k w - - 0 1").expect("корректный FEN для превращения");
    let mut game = Game::new(pos);
    let mv = parse_move(&game.pos, "a8=Q").expect("превращение должно разбираться");
    game.play(mv);
    let (by_white, by_black) = captured_pieces(&game);
    assert!(by_white.is_empty());
    assert!(by_black.is_empty());
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::new();
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            for ch in chars.by_ref() {
                if ch == 'm' {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[test]
fn экран_укладывается_в_80_колонок() {
    let game = Game::new(Position::start());
    let variants = [
        RenderOptions::default(),
        RenderOptions {
            color: false,
            ..Default::default()
        },
        RenderOptions {
            color: false,
            unicode: false,
            ..Default::default()
        },
    ];
    for opts in variants {
        let screen = render_state(&game, &opts, Mode::TwoHumans, 2, None, &[], Some("тест"));
        let lines: Vec<&str> = screen.lines().collect();
        assert_eq!(lines.len(), 21, "экран должен быть 21 строка");
        for line in lines {
            let visible = strip_ansi(line);
            assert!(
                visible.chars().count() <= 80,
                "строка шире 80 колонок: {visible:?}"
            );
        }
        let clean = strip_ansi(&screen);
        assert!(clean.contains("HUD"));
        assert!(clean.contains("тест"));
    }
}
