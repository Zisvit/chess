# chess

Терминальные шахматы на чистом Rust — **без внешних зависимостей** (только `std`).

Свой движок (0x88, легальные ходы, оценка, minimax + alpha-beta + quiescence + TT), книжка дебютов по схеме и ANSI-интерфейс с темами, размерами поля и HUD.

![Доска и HUD](docs/board.png)

## Почему это удобно

- **Zero deps:** сборка без crates.io-зависимостей.
- **Играешь как хочешь:** человек vs ИИ, ИИ vs ИИ, два игрока.
- **Красиво в терминале:** 6 тем, 3 размера доски, 3 стиля фигур, 3 раскладки HUD.
- **Настраивается:** конфиг `~/.config/chess/config`, CLI-флаги, команды внутри игры.
- **Приоритет настроек:** `CLI > конфиг > дефолты темы`.

## Быстрый старт

```bash
make install
chess            # интерактивное меню
chess --mode ai  # сразу против ИИ
```

Для разработки:

```bash
make play
make ai
make demo
make test
make check
```

Без установки:

```bash
cargo run --release
# аргументы после --
cargo run --release -- --theme nord --hud below
```

## Режимы

| Ключ | Что делает |
|---|---|
| `--mode ai` | человек против ИИ (`--color white|black`) |
| `--mode ai-ai` | ИИ против ИИ (демо) |
| `--mode two` | два игрока за одной доской |
| без ключей | меню выбора режима |

Дополнительно: `--level 1|2|3`, `--fen <FEN>`, `--legal-moves`, `--perft <N>`.

## Внешний вид

### Темы

| Тема | Настроение | `pieces = auto` |
|---|---|---|
| `cyber` | неон 2077 (по умолчанию) | `solid` |
| `classic` | дерево и крем | `classic` |
| `nord` | северный минимализм | `solid` |
| `matrix` | цифровой дождь | `solid` |
| `amber` | янтарный ретро-терминал | `solid` |
| `mono` | графит без цвета | `solid` |

![Список тем](docs/themes.png)

Переключение: `--theme classic` или команда `theme classic` в игре. Русские алиасы: `кибер`, `классика`, `норд`, `матрица`, `янтарь`, `моно`.

### Размер поля

| Размер | Клетка | Ширина | Высота |
|---|---:|---:|---:|
| `compact` | 3×2 | 32 | 18 |
| `normal` | 4×2 | 40 | 18 |
| `grand` | 5×3 | 48 | 26 |

### Фигуры / HUD

- Фигуры: `auto`, `solid`, `classic`, `outline` (`--no-color` принудительно делает `classic`).
- HUD: `right`, `below`, `none`.

## Галерея

`classic`, поле `normal`, HUD справа:

![Тема classic](docs/classic.png)

`nord`, HUD снизу:

![Тема nord, HUD снизу](docs/below.png)

`matrix`, поле `grand`:

![Тема matrix, поле grand](docs/grand.png)

## Настройки

| Флаг | Значение |
|---|---|
| `--theme <имя>` | `cyber`, `classic`, `nord`, `matrix`, `amber`, `mono` |
| `--size <имя>` | `compact`, `normal`, `grand` |
| `--pieces <стиль>` | `auto`, `solid`, `classic`, `outline` |
| `--hud <раскладка>` | `right`, `below`, `none` |
| `--config <файл>` | путь к конфигу |
| `--no-color` | без ANSI-цветов |

## Архитектура

```text
src/
  board.rs   # представление доски (0x88)
  moves.rs   # генерация ходов
  rules.rs   # правила/легальность
  engine.rs  # поиск (minimax/alpha-beta/quiescence/TT)
  eval.rs    # оценка позиции
  book.rs    # дебютная схема
  render.rs  # отрисовка доски/фигур
  ui.rs      # интерфейс/команды
  config.rs  # конфиг/настройки
  main.rs    # CLI и запуск
```

## Проверка

```bash
cargo test
cargo build --release
```
