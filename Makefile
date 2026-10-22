# Управление терминальными шахматами.
# Самый простой запуск: make install → команда `chess` из любого места.

BIN     := chess
PREFIX  ?= $(HOME)/.local
RELEASE := target/release/$(BIN)

.PHONY: all build play ai demo test check install uninstall clean

all: build

build:
	cargo build --offline --release

play: build
	./$(RELEASE)

ai: build
	./$(RELEASE) --mode ai

demo: build
	./$(RELEASE) --mode ai-ai

test:
	cargo test --offline

check:
	cargo clippy --offline --all-targets -- -D warnings
	cargo fmt --check

install: build
	install -Dm755 $(RELEASE) $(PREFIX)/bin/$(BIN)
	@echo "Готово: $(PREFIX)/bin/$(BIN) — запускайте командой chess"

uninstall:
	rm -f $(PREFIX)/bin/$(BIN)

clean:
	cargo clean
