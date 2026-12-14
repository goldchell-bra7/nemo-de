CARGO ?= cargo
PREFIX ?= /usr/local
BINDIR ?= $(PREFIX)/bin
SESSIONDIR ?= /usr/share/wayland-sessions
CARGO_TARGET_DIR ?= target
export CARGO_TARGET_DIR

.PHONY: build install

build:
	$(CARGO) build --locked --release

install:
	install -d "$(DESTDIR)$(BINDIR)" "$(DESTDIR)$(SESSIONDIR)" "$(DESTDIR)$(PREFIX)/share/applications"
	install -m 755 "$(CARGO_TARGET_DIR)/release/nemo-de" "$(CARGO_TARGET_DIR)/release/nemo-settings" "$(CARGO_TARGET_DIR)/release/nemo-launcher" "$(CARGO_TARGET_DIR)/release/nemo-monitor" "$(DESTDIR)$(BINDIR)/"
	install -m 644 nemo-de.desktop "$(DESTDIR)$(SESSIONDIR)/nemo-de.desktop"
	install -m 644 assets/org.nemode.Monitor.desktop "$(DESTDIR)$(PREFIX)/share/applications/"

.PHONY: build-offline test-offline dist check-offline

build-offline:
	$(CARGO) build --frozen --release --all-features

test-offline:
	$(CARGO) test --frozen --release --all-features

dist:
	CARGO="$(CARGO)" bash scripts/dist.sh

check-offline:
	bash scripts/check-offline.sh
