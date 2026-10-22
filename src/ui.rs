//! Интерфейс: меню режимов, игровой цикл, команды, панель состояния.

use std::io::{self, BufRead, Write};
use std::time::Duration;

use crate::board::{Color, Position, Sq};
use crate::book;
use crate::engine::{format_score, Limits, Searcher};
use crate::eval::evaluate_white;
use crate::hash::hash_position;
use crate::moves::{generate_legal, make_move, Move};
use crate::pgn;
use crate::render::{self, RenderOptions};
use crate::rules::{in_check, insufficient_material};
use crate::san::{move_to_san, parse_move};

/// Режим партии.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Человек за `human_color` против ИИ.
    VsAi { human_color: Color },
    /// ИИ против ИИ.
    AiVsAi,
    /// Двое людей за одной доской.
    TwoHumans,
}

impl Mode {
    fn label(self) -> &'static str {
        match self {
            Mode::VsAi {
                human_color: Color::White,
            } => "человек (белые) против ИИ",
            Mode::VsAi {
                human_color: Color::Black,
            } => "человек (чёрные) против ИИ",
            Mode::AiVsAi => "ИИ против ИИ",
            Mode::TwoHumans => "двое за одной доской",
        }
    }
}

/// Партия: текущая позиция, история ходов и история позиций (для отката и повторов).
pub struct Game {
    pub start: Position,
    pub pos: Position,
    pub moves: Vec<Move>,
    pub positions: Vec<Position>,
    /// Цвет сдавшегося игрока, если партия закончилась сдачей.
    pub resigned: Option<Color>,
}

impl Game {
    pub fn new(start: Position) -> Game {
        Game {
            start: start.clone(),
            pos: start.clone(),
            moves: Vec::new(),
            positions: vec![start],
            resigned: None,
        }
    }

    /// Сделать ход.
    pub fn play(&mut self, mv: Move) {
        self.pos = make_move(&self.pos, &mv);
        self.moves.push(mv);
        self.positions.push(self.pos.clone());
    }

    /// Откатить последний ход.
    pub fn undo(&mut self) -> Option<Move> {
        let mv = self.moves.pop()?;
        self.positions.pop();
        self.pos = self.positions.last()?.clone();
        Some(mv)
    }

    /// SAN всех сделанных ходов.
    pub fn sans(&self) -> Vec<String> {
        let mut pos = self.start.clone();
        let mut out = Vec::with_capacity(self.moves.len());
        for mv in &self.moves {
            out.push(move_to_san(&pos, mv));
            pos = make_move(&pos, mv);
        }
        out
    }
}

/// Состояние партии.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Playing,
    Check,
    Checkmate(Color),
    Stalemate,
    DrawRepetition,
    DrawFifty,
    DrawMaterial,
    /// Сдача: победитель — указанный цвет.
    Resigned(Color),
}

impl Status {
    /// Человекочитаемый текст.
    pub fn text(self) -> String {
        match self {
            Status::Playing => "партия продолжается".to_string(),
            Status::Check => "шах!".to_string(),
            Status::Checkmate(winner) => format!("мат! победили {}", winner.name()),
            Status::Stalemate => "пат — ничья".to_string(),
            Status::DrawRepetition => "ничья: троекратное повторение".to_string(),
            Status::DrawFifty => "ничья: правило 50 ходов".to_string(),
            Status::DrawMaterial => "ничья: недостаточно материала".to_string(),
            Status::Resigned(winner) => format!(
                "{} сдался, победили {}",
                winner.opposite().name(),
                winner.name()
            ),
        }
    }

    /// Партия окончена?
    pub fn is_over(self) -> bool {
        !matches!(self, Status::Playing | Status::Check)
    }

    /// Результат партии в нотации PGN.
    pub fn result(self) -> &'static str {
        match self {
            Status::Checkmate(Color::White) | Status::Resigned(Color::White) => "1-0",
            Status::Checkmate(Color::Black) | Status::Resigned(Color::Black) => "0-1",
            Status::Stalemate
            | Status::DrawRepetition
            | Status::DrawFifty
            | Status::DrawMaterial => "1/2-1/2",
            _ => "*",
        }
    }
}

/// Определить состояние партии.
pub fn status(game: &Game) -> Status {
    if let Some(loser) = game.resigned {
        return Status::Resigned(loser.opposite());
    }
    if generate_legal(&game.pos).is_empty() {
        return if in_check(&game.pos, game.pos.turn) {
            Status::Checkmate(game.pos.turn.opposite())
        } else {
            Status::Stalemate
        };
    }
    if game.pos.halfmove >= 100 {
        return Status::DrawFifty;
    }
    if insufficient_material(&game.pos) {
        return Status::DrawMaterial;
    }
    let key = hash_position(&game.pos);
    let repeats = game
        .positions
        .iter()
        .filter(|p| hash_position(p) == key)
        .count();
    if repeats >= 3 {
        return Status::DrawRepetition;
    }
    if in_check(&game.pos, game.pos.turn) {
        Status::Check
    } else {
        Status::Playing
    }
}

/// Материальный счёт: разница белых и чёрных в пешках.
pub fn material_balance(game: &Game) -> i32 {
    let mut w = 0;
    let mut b = 0;
    for (_, p) in game.pos.pieces() {
        let v = p.kind.value();
        if p.color == Color::White {
            w += v;
        } else {
            b += v;
        }
    }
    (w - b) / 100
}

/// Ход ИИ: сначала книга, потом минимакс.
fn ai_move(game: &Game, level: u8, ai_color: Color) -> Option<(Move, String)> {
    let sans = game.sans();
    if let Some(bm) = book::book_move(&sans, &game.pos, ai_color) {
        if let Ok(mv) = parse_move(&game.pos, bm.san) {
            let last = sans.last().cloned().unwrap_or_else(|| "—".to_string());
            return Some((mv, format!("книга: IF {last} → {} ({})", bm.san, bm.reason)));
        }
    }
    let limits = match level {
        1 => Limits::new(1, 1_500),
        2 => Limits::new(2, 3_000),
        _ => Limits::new(6, 6_000),
    };
    let mut searcher = Searcher::new();
    let res = searcher.search(&game.pos, limits);
    res.best
        .map(|mv| (mv, format!("{} ({} узлов)", res.reason, res.nodes)))
}

/// Панель состояния: доска + строка статуса + список ходов.
pub fn render_state(
    game: &Game,
    opts: &RenderOptions,
    mode: Mode,
    level: u8,
    selected: Option<Sq>,
    targets: &[Sq],
) -> String {
    let mut out = String::new();
    out.push_str(&render::render_board(
        &game.pos,
        opts,
        game.moves.last(),
        selected,
        targets,
    ));

    let st = status(game);
    let balance = material_balance(game);
    let eval = evaluate_white(&game.pos);
    let eval_text = if opts.color {
        let (r, g, b) = if eval >= 0 {
            (57, 255, 136)
        } else {
            (255, 88, 110)
        };
        format!("\x1b[38;2;{r};{g};{b}m{:+.2}\x1b[0m", eval as f64 / 100.0)
    } else {
        format!("{:+.2}", eval as f64 / 100.0)
    };
    let check_mark = if st == Status::Check {
        if opts.color {
            "  ·  \x1b[1m\x1b[38;2;255;80;110mШАХ!\x1b[0m".to_string()
        } else {
            "  ·  ШАХ!".to_string()
        }
    } else {
        String::new()
    };
    out.push_str(&format!(
        "  ▸ {}  ·  ход #{}  ·  оценка {}  ·  материал {:+}{}\n",
        if game.pos.turn == Color::White {
            "белые ходят"
        } else {
            "чёрные ходят"
        },
        game.pos.fullmove,
        eval_text,
        balance,
        check_mark,
    ));

    let mut hud = format!("  режим: {}  ·  уровень ИИ: {}", mode.label(), level);
    if st.is_over() {
        hud.push_str(&format!("  ·  {}", st.text()));
    }
    if opts.color {
        out.push_str(&format!("\x1b[38;2;150;120;180m{hud}\x1b[0m\n"));
    } else {
        out.push_str(&hud);
        out.push('\n');
    }

    let sans = game.sans();
    if !sans.is_empty() {
        out.push_str("  Ходы: ");
        for (i, san) in sans.iter().enumerate() {
            if i % 2 == 0 {
                out.push_str(&format!("{}. {} ", i / 2 + 1, san));
            } else {
                out.push_str(&format!("{san} "));
            }
            if i % 6 == 5 {
                out.push('\n');
                out.push_str("        ");
            }
        }
        out.push('\n');
    }
    out
}

fn print_state(
    game: &Game,
    opts: &RenderOptions,
    mode: Mode,
    level: u8,
    selected: Option<Sq>,
    targets: &[Sq],
) {
    print!(
        "{}",
        render_state(game, opts, mode, level, selected, targets)
    );
    let _ = io::stdout().flush();
}

fn help_text() -> String {
    "\
Команды:
  help, ?          — эта справка
  board, b         — перерисовать доску
  moves, m         — список ходов
  legal [e2]       — легальные ходы (все или из клетки)
  undo             — откатить последний ход
  fen              — текущая позиция в FEN
  pgn              — партия в PGN
  save [файл]      — сохранить партию
  load <файл>      — загрузить партию
  level <1|2|3>    — сложность ИИ
  mode             — выбрать режим заново (новая партия)
  flip             — перевернуть доску
  resign           — сдаться
  new              — новая партия
  quit, q          — выход

Ход вводится в шахматной нотации (e4, Nf3, exd5, O-O, e8=Q) или UCI (e2e4).
Можно нажать на клетку: e2 — покажет легальные ходы этой фигуры."
        .to_string()
}

/// Основной игровой цикл.
pub fn run(opts: RenderOptions, mut mode: Mode, mut level: u8, start: Position) -> io::Result<()> {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut game = Game::new(start);
    let mut opts = opts;
    let mut selected: Option<Sq> = None;
    let mut targets: Vec<Sq> = Vec::new();

    println!("  {}  ·  уровень ИИ: {}", mode.label(), level);
    println!("  Введите ход (например e4 или Nf3) или help. Выход: quit\n");

    loop {
        print_state(&game, &opts, mode, level, selected, &targets);
        let st = status(&game);

        if st.is_over() {
            println!("\n  ПАРТИЯ ОКОНЧЕНА: {}", st.text());
            println!("  Введите new (новая партия), mode (сменить режим) или quit (выход).");
            let mut line = String::new();
            if input.read_line(&mut line)? == 0 {
                return Ok(());
            }
            match line.trim().to_lowercase().as_str() {
                "new" | "n" => {
                    game = Game::new(game.start.clone());
                    selected = None;
                    targets.clear();
                    continue;
                }
                "mode" | "menu" | "режим" => {
                    if let Ok((m, l)) = choose_mode_from(&mut input, &opts, &game.start) {
                        mode = m;
                        level = l;
                    }
                    game = Game::new(game.start.clone());
                    selected = None;
                    targets.clear();
                    continue;
                }
                "pgn" => {
                    println!("\n{}", pgn::to_pgn(&game.start, &game.moves, st.result()));
                    continue;
                }
                "quit" | "q" | "exit" | "выход" => return Ok(()),
                _ => continue,
            }
        }

        // Ход ИИ?
        let ai_color = match mode {
            Mode::VsAi { human_color } => human_color.opposite(),
            Mode::AiVsAi | Mode::TwoHumans => game.pos.turn,
        };
        let ai_turn = match mode {
            Mode::TwoHumans => false,
            Mode::AiVsAi => true,
            Mode::VsAi { human_color } => game.pos.turn != human_color,
        };

        if ai_turn {
            std::thread::sleep(Duration::from_millis(300));
            match ai_move(&game, level, ai_color) {
                Some((mv, reason)) => {
                    let san = move_to_san(&game.pos, &mv);
                    println!("  ИИ ({}) играет {san} — {reason}", ai_color.name());
                    game.play(mv);
                    selected = None;
                    targets.clear();
                    continue;
                }
                None => {
                    println!("  ИИ не нашёл хода.");
                    std::thread::sleep(Duration::from_millis(800));
                    continue;
                }
            }
        }

        // Ход человека.
        print!("  Ваш ход → ");
        let _ = io::stdout().flush();
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let raw = line.trim().to_string();
        if raw.is_empty() {
            continue;
        }
        let mut parts = raw.split_whitespace();
        let cmd = parts.next().unwrap_or("").to_lowercase();
        let arg = parts.next().unwrap_or("").to_string();

        match cmd.as_str() {
            "help" | "?" | "помощь" => println!("\n{}\n", help_text()),
            "board" | "b" | "доска" => {}
            "moves" | "m" | "ходы" => {
                let sans = game.sans();
                if sans.is_empty() {
                    println!("  Ходов пока нет.");
                } else {
                    println!("  {}", sans.join(" "));
                }
            }
            "legal" | "легальные" => {
                let moves = generate_legal(&game.pos);
                let square = render::parse_square(&arg);
                if let Some(sq) = square {
                    if game.pos.squares[sq as usize].is_none() {
                        println!("  На {} нет фигуры.", render::square_name(sq));
                        continue;
                    }
                }
                let filtered: Vec<&Move> = match square {
                    Some(sq) => moves.iter().filter(|m| m.from == sq).collect(),
                    None => moves.iter().collect(),
                };
                if filtered.is_empty() {
                    println!("  Нет легальных ходов.");
                } else {
                    let list: Vec<String> =
                        filtered.iter().map(|m| move_to_san(&game.pos, m)).collect();
                    println!("  {}", list.join(", "));
                }
            }
            "undo" | "u" | "откат" | "takeback" => {
                if let Some(mv) = game.undo() {
                    let san = move_to_san(game.positions.last().unwrap_or(&game.start), &mv);
                    println!("  Откат хода {san}.");
                } else {
                    println!("  Откатывать нечего.");
                }
                selected = None;
                targets.clear();
            }
            "fen" => println!("  {}", game.pos.to_fen()),
            "pgn" => println!(
                "\n{}",
                pgn::to_pgn(&game.start, &game.moves, status(&game).result())
            ),
            "save" => {
                let path = if arg.is_empty() {
                    "chess.chesssave"
                } else {
                    arg.as_str()
                };
                match save_game(&game, path) {
                    Ok(()) => println!("  Сохранено: {path}"),
                    Err(e) => println!("  Не удалось сохранить: {e}"),
                }
            }
            "load" => {
                if arg.is_empty() {
                    println!("  Укажи файл: load <файл>");
                } else {
                    match load_game(&arg) {
                        Ok(g) => {
                            game = g;
                            selected = None;
                            targets.clear();
                            println!("  Загружено: {arg}");
                        }
                        Err(e) => println!("  Не удалось загрузить: {e}"),
                    }
                }
            }
            "level" | "уровень" => match arg.parse::<u8>() {
                Ok(l) if (1..=3).contains(&l) => {
                    level = l;
                    println!("  Уровень ИИ: {level}");
                }
                _ => println!("  Уровень должен быть 1, 2 или 3."),
            },
            "mode" | "menu" | "режим" => {
                match choose_mode_from(&mut input, &opts, &game.start) {
                    Ok((m, l)) => {
                        mode = m;
                        level = l;
                        game = Game::new(game.start.clone());
                        selected = None;
                        targets.clear();
                        println!("  Режим: {}, уровень ИИ: {level}.", mode.label());
                    }
                    Err(e) => println!("  Не удалось выбрать режим: {e}"),
                }
            }
            "flip" | "флип" => opts.flip = !opts.flip,
            "resign" | "сдаться" => {
                let loser = game.pos.turn;
                game.resigned = Some(loser);
                println!(
                    "  {} сдался. Победили {}.",
                    loser.name(),
                    loser.opposite().name()
                );
            }
            "new" | "n" | "новая" => {
                game = Game::new(game.start.clone());
                selected = None;
                targets.clear();
                println!("  Новая партия.");
            }
            "quit" | "q" | "exit" | "выход" => return Ok(()),
            _ => {
                // Ход в шахматной нотации или UCI.
                match parse_move(&game.pos, &raw) {
                    Ok(mv) => {
                        game.play(mv);
                        selected = None;
                        targets.clear();
                    }
                    Err(_) => {
                        // Может, это выбор клетки?
                        if let Some(sq) = render::parse_square(&cmd) {
                            // Если фигура уже выбрана, а это её цель — играем ход.
                            if let Some(from) = selected {
                                if targets.contains(&sq) {
                                    let uci = format!(
                                        "{}{}",
                                        render::square_name(from),
                                        render::square_name(sq)
                                    );
                                    if let Ok(mv) = parse_move(&game.pos, &uci) {
                                        game.play(mv);
                                        selected = None;
                                        targets.clear();
                                        continue;
                                    }
                                }
                            }
                            match game.pos.squares[sq as usize] {
                                Some(piece) if piece.color == game.pos.turn => {
                                    selected = Some(sq);
                                    let moves: Vec<Move> = generate_legal(&game.pos)
                                        .into_iter()
                                        .filter(|m| m.from == sq)
                                        .collect();
                                    targets = moves.iter().map(|m| m.to).collect();
                                    let list: Vec<String> =
                                        moves.iter().map(|m| move_to_san(&game.pos, m)).collect();
                                    println!(
                                        "  {} → {}",
                                        render::describe_square(&game.pos, sq),
                                        list.join(", ")
                                    );
                                }
                                Some(_) => {
                                    println!("  Там не ваша фигура.");
                                }
                                None => {
                                    println!("  Пустая клетка.");
                                }
                            }
                        } else {
                            println!("  Не понял ход «{raw}». Введите help для справки.");
                        }
                    }
                }
            }
        }
    }
}

/// Сохранить партию в текстовый файл.
pub fn save_game(game: &Game, path: &str) -> std::io::Result<()> {
    let sans = game.sans();
    let content = format!(
        "# terminal-chess save v1\nfen {}\nmoves {}\n",
        game.start.to_fen(),
        sans.join(" ")
    );
    std::fs::write(path, content)
}

/// Загрузить партию из файла.
pub fn load_game(path: &str) -> Result<Game, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut start = Position::start();
    let mut sans: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("fen ") {
            start = Position::from_fen(rest.trim())?;
        } else if let Some(rest) = line.strip_prefix("moves ") {
            sans = rest.split_whitespace().map(|s| s.to_string()).collect();
        }
    }
    let mut game = Game::new(start);
    for san in sans {
        let mv = parse_move(&game.pos, &san)?;
        game.play(mv);
    }
    Ok(game)
}

/// Меню выбора режима (экран интерфейса: доска + список режимов).
pub fn choose_mode(opts: &RenderOptions, start: &Position) -> io::Result<(Mode, u8)> {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    choose_mode_from(&mut input, opts, start)
}

/// Меню режима с произвольным потоком ввода (для REPL и тестов).
pub fn choose_mode_from<R: BufRead>(
    input: &mut R,
    opts: &RenderOptions,
    start: &Position,
) -> io::Result<(Mode, u8)> {
    print!("\n{}", render::render_board(start, opts, None, None, &[]));
    println!("  ВЫБОР РЕЖИМА");
    println!("    1) человек (белые) против ИИ");
    println!("    2) человек (чёрные) против ИИ");
    println!("    3) ИИ против ИИ");
    println!("    4) двое за одной доской");
    println!("    Enter — человек (белые) против ИИ");
    print!("  Режим [1-4]: ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        return Ok((
            Mode::VsAi {
                human_color: Color::White,
            },
            2,
        ));
    }
    let mode = match line.trim() {
        "2" => Mode::VsAi {
            human_color: Color::Black,
        },
        "3" => Mode::AiVsAi,
        "4" => Mode::TwoHumans,
        _ => Mode::VsAi {
            human_color: Color::White,
        },
    };

    let level = match mode {
        Mode::TwoHumans => 2,
        _ => {
            println!("  Сложность: 1) легко  2) средне  3) сложно   (Enter — средне)");
            print!("  Уровень [1-3]: ");
            let _ = io::stdout().flush();
            let mut l2 = String::new();
            if input.read_line(&mut l2)? == 0 {
                return Ok((mode, 2));
            }
            match l2.trim() {
                "1" => 1,
                "3" => 3,
                _ => 2,
            }
        }
    };
    Ok((mode, level))
}

/// Вспомогательное: текст оценки для панели.
pub fn score_text(game: &Game) -> String {
    format_score(evaluate_white(&game.pos))
}
