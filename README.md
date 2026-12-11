# chess

Терминальные шахматы на чистом Rust — без внешних зависимостей, только `std` и ANSI. Быстрый локальный движок, несколько режимов игры и настраиваемый TUI прямо в терминале.

<p align="center">
  <img src="docs/board.png" alt="chess board" width="900">
</p>

## Что внутри

- **Режимы:** человек vs ИИ, ИИ vs ИИ, два игрока за одной доской.
- **Движок:** представление доски 0x88, minimax + alpha-beta, quiescence search, transposition table, дебютная книга.
- **Интерфейс:** Unicode/ASCII фигуры, темы, размеры доски, позиция HUD, flip доски.
- **Инструменты:** загрузка FEN, вывод легальных ходов (UCI), perft, конфиг по умолчанию.
- **Без зависимостей:** сборка обычным `cargo build`.

## Быстрый старт

```bash
# запустить игру
cargo run

# сразу против ИИ (белыми), уровень 2
cargo run -- --mode ai --color white --level 2

# ИИ против ИИ
cargo run -- --mode ai-ai

# два игрока
cargo run -- --mode two
```

## CLI

```bash
chess                 # игра; режим выбирается в интерфейсе
chess --mode ai       # человек против ИИ (--color white|black)
chess --mode ai-ai    # ИИ против ИИ
chess --mode two      # двое за одной доской
chess --level 3       # сложность ИИ: 1..3
chess --fen <FEN>     # начать с позиции
chess --legal-moves   # вывести легальные ходы позиции (UCI) и выйти
chess --perft <N>     # число узлов перебора на глубине N
chess --no-color      # без ANSI-цветов
chess --ascii         # ASCII-фигуры
chess --flip          # доска от чёрных
```

### Внешний вид

```bash
chess --theme cyber|classic|nord|matrix|amber|mono
chess --size compact|normal|grand
chess --pieces auto|solid|classic|outline
chess --hud right|below|none
chess --config <файл>   # по умолчанию ~/.config/chess/config
```

Примеры:

```bash
chess --mode ai --color black --level 2
chess --theme classic --size grand
chess --hud below --theme nord
chess --fen "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1" --legal-moves
```

## Управление в игре

| Клавиша | Действие |
|---|---|
| `↑/↓` или `j/k` | Навигация |
| `Enter` | Выбор / подтверждение |
| `Esc` | Назад / выход |
| `t` | Сменить тему |
| `s` | Сменить размер |
| `p` | Сменить стиль фигур |
| `h` | Позиция HUD |

## Скриншоты

| | |
|---|---|
| ![menu](docs/menu.png) | ![themes](docs/themes.png) |
| ![classic](docs/classic.png) | ![grand](docs/grand.png) |
| ![below](docs/below.png) | |

## Архитектура

```text
src/
  main.rs    # CLI и запуск
  ui.rs      # TUI/интерфейс
  render.rs  # отрисовка доски/темы
  engine.rs  # поиск хода (minimax/alpha-beta/quiescence/TT)
  eval.rs    # оценка позиции
  book.rs    # дебютная книга
  moves.rs   # генерация ходов
  rules.rs   # правила шахмат
  board.rs   # состояние доски (0x88)
  san.rs     # нотация
  pgn.rs     # PGN
  config.rs  # конфиг/параметры
```

## Проверка

```bash
cargo test
cargo run -- --perft 3
```
