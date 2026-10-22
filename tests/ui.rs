//! Меню выбора режима в интерфейсе.

use std::io::Cursor;

use chess::board::{Color, PieceKind, Position};
use chess::render::RenderOptions;
use chess::san::parse_move;
use chess::theme::{BoardSize, HudLayout, PieceChoice, PieceStyle, ThemeName};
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

#[test]
fn раскладки_и_размеры_дают_нужную_высоту() {
    let game = Game::new(Position::start());
    let cases = [
        (RenderOptions::default(), 21),
        (
            RenderOptions {
                size: BoardSize::Compact,
                ..Default::default()
            },
            21,
        ),
        (
            RenderOptions {
                size: BoardSize::Grand,
                ..Default::default()
            },
            29,
        ),
        (
            RenderOptions {
                hud: HudLayout::Below,
                ..Default::default()
            },
            27,
        ),
        (
            RenderOptions {
                hud: HudLayout::None,
                ..Default::default()
            },
            22,
        ),
        (
            RenderOptions {
                size: BoardSize::Grand,
                hud: HudLayout::Below,
                ..Default::default()
            },
            35,
        ),
        (
            RenderOptions {
                size: BoardSize::Grand,
                hud: HudLayout::None,
                ..Default::default()
            },
            30,
        ),
    ];
    for (opts, expected) in cases {
        let screen = render_state(&game, &opts, Mode::TwoHumans, 2, None, &[], None);
        let lines: Vec<&str> = screen.lines().collect();
        assert_eq!(
            lines.len(),
            expected,
            "неверная высота для {:?}/{:?}",
            opts.size,
            opts.hud
        );
        for line in lines {
            let visible = strip_ansi(line);
            assert!(
                visible.chars().count() <= 80,
                "строка шире 80 колонок ({}): {visible:?}",
                opts.size.label()
            );
        }
    }
}

#[test]
fn каждая_тема_рисует_свой_заголовок() {
    let game = Game::new(Position::start());
    for theme in ThemeName::ALL {
        let opts = RenderOptions {
            theme,
            palette: theme.palette(),
            ..Default::default()
        };
        let screen = render_state(&game, &opts, Mode::AiVsAi, 3, None, &[], None);
        let clean = strip_ansi(&screen);
        assert!(
            clean.contains(theme.title()),
            "в экране нет заголовка темы {}: {clean}",
            theme.label()
        );
        assert!(clean.contains("HUD"));
    }
}

#[test]
fn стили_фигур_и_режим_без_цвета() {
    let default = RenderOptions::default();
    assert_eq!(default.piece_style(), PieceStyle::Solid);

    let mut classic = RenderOptions {
        theme: ThemeName::Classic,
        palette: ThemeName::Classic.palette(),
        ..Default::default()
    };
    assert_eq!(classic.piece_style(), PieceStyle::Classic);

    classic.pieces = PieceChoice::Outline;
    assert_eq!(classic.piece_style(), PieceStyle::Outline);

    classic.color = false;
    assert_eq!(
        classic.piece_style(),
        PieceStyle::Classic,
        "без цвета стороны должны различаться контуром/заливкой"
    );
    assert_eq!(classic.pieces_label(), "outline→classic");
}

#[test]
fn меню_работает_с_кастомным_видом() {
    let mut cursor = Cursor::new(b"4\n".as_slice());
    let opts = RenderOptions {
        theme: ThemeName::Nord,
        palette: ThemeName::Nord.palette(),
        size: BoardSize::Grand,
        hud: HudLayout::Below,
        ..Default::default()
    };
    let mode = choose_mode_from(&mut cursor, &opts, &Position::start())
        .expect("меню должно работать с кастомной темой");
    assert_eq!(mode, (Mode::TwoHumans, 2));
}
