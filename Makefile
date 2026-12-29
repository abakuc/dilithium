.PHONY: build verify integration
build:
	cargo build --locked --release --target wasm32-unknown-unknown
	mkdir -p out
	cp target/wasm32-unknown-unknown/release/dilithium.wasm out/
	go build -mod=readonly -trimpath -o out/dilithium ./cmd/dilithium
verify: build
	cargo fmt --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo clippy --locked --target wasm32-unknown-unknown -- -D warnings
	cargo test --locked
	test -z "$$(gofmt -l cmd)"
	go vet ./...
	go test -race -count=1 ./...
	./out/dilithium verify

FERENGINAR ?= ../ferenginar
LATINUM ?= ../latinum
integration: verify
	$(MAKE) -C "$(FERENGINAR)" energy-build
	@set -eu; work=$$(mktemp -d); trap 'rm -f "$$work/expected" "$$work/actual"; rmdir "$$work"' EXIT; \
	(cd "$(FERENGINAR)" && ./out/energy) > "$$work/expected"; \
	./out/dilithium simulate --scenario fleet > "$$work/actual"; \
	cmp "$$work/expected" "$$work/actual"; \
	$(MAKE) -C "$(LATINUM)" verify-energy EV01_TRACE="$$work/actual"

.PHONY: ledger
ledger: build
	cd "$(LATINUM)" && go build -o "$(CURDIR)/out/energy" ./cmd/energy && go test -c -o "$(CURDIR)/out/ledger.test" ./cmd/ledger
