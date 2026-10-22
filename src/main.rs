//! CLI терминальных шахмат.

use std::process::ExitCode;

use chess::board::{Color, Position};
use chess::moves::generate_legal;
use chess::render::RenderOptions;
use chess::ui::{self, Mode};

const HELP: &str = "\
Терминальные шахматы (Rust, без зависимостей)

Использование:
  chess                 — игра; режим выбирается в интерфейсе
  chess --mode ai       — сразу человек против ИИ (цвет: --color white|black)
  chess --mode ai-ai    — ИИ против ИИ
  chess --mode two      — двое за одной доской
  chess --level 3       — сложность ИИ: 1 (легко), 2 (средне), 3 (сложно)
  chess --fen <FEN>     — начать с позиции
  chess --legal-moves   — вывести легальные ходы текущей позиции (UCI) и выйти
  chess --perft <N>     — число узлов перебора на глубине N
  chess --no-color      — без ANSI-цветов
  chess --ascii         — ASCII-фигуры вместо юникодных

Примеры:
  chess --mode ai --color black --level 2
  chess --fen \"8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1\" --legal-moves
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opts = RenderOptions::default();
    let mut mode: Option<Mode> = None;
    let mut level: u8 = 2;
    let mut human_color = Color::White;
    let mut fen: Option<String> = None;
    let mut legal_moves = false;
    let mut perft: Option<u32> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "--mode" => {
                i += 1;
                mode = Some(match args.get(i).map(|s| s.as_str()) {
                    Some("ai") => Mode::VsAi { human_color },
                    Some("ai-ai") => Mode::AiVsAi,
                    Some("two") => Mode::TwoHumans,
                    Some(other) => {
                        eprintln!("Неизвестный режим: {other}");
                        return ExitCode::FAILURE;
                    }
                    None => {
                        eprintln!("--mode требует значения: ai | ai-ai | two");
                        return ExitCode::FAILURE;
                    }
                });
            }
            "--color" => {
                i += 1;
                human_color = match args.get(i).map(|s| s.as_str()) {
                    Some("black") | Some("b") => Color::Black,
                    _ => Color::White,
                };
                if let Some(Mode::VsAi { .. }) = mode {
                    mode = Some(Mode::VsAi { human_color });
                }
            }
            "--level" => {
                i += 1;
                level = args
                    .get(i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(2)
                    .clamp(1, 3);
            }
            "--fen" => {
                i += 1;
                match args.get(i) {
                    Some(f) => fen = Some(f.clone()),
                    None => {
                        eprintln!("--fen требует FEN");
                        return ExitCode::FAILURE;
                    }
                }
            }
            "--legal-moves" => legal_moves = true,
            "--perft" => {
                i += 1;
                match args.get(i).and_then(|s| s.parse().ok()) {
                    Some(d) => perft = Some(d),
                    None => {
                        eprintln!("--perft требует глубину");
                        return ExitCode::FAILURE;
                    }
                }
            }
            "--no-color" => opts.color = false,
            "--ascii" => opts.unicode = false,
            other => {
                eprintln!("Неизвестный аргумент: {other}\n\n{HELP}");
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }

    let start = match fen {
        Some(f) => match Position::from_fen(&f) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Некорректный FEN: {e}");
                return ExitCode::FAILURE;
            }
        },
        None => Position::start(),
    };

    if legal_moves {
        let mut moves: Vec<String> = generate_legal(&start).iter().map(|m| m.uci()).collect();
        moves.sort();
        for m in moves {
            println!("{m}");
        }
        return ExitCode::SUCCESS;
    }

    if let Some(depth) = perft {
        println!("{}", chess::moves::perft(&start, depth));
        return ExitCode::SUCCESS;
    }

    let (mode, level) = match mode {
        Some(m) => (m, level),
        None => match ui::choose_mode(&opts, &start) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Ошибка ввода: {e}");
                return ExitCode::FAILURE;
            }
        },
    };

    if let Err(e) = ui::run(opts, mode, level, start) {
        eprintln!("Ошибка: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
