# ARA 726 — Feature Flags
.PHONY: build test demo flags simular serve grafico assets check clean

build:
	cargo build --release

test:
	cargo test

demo: build
	./bin/ara726 demo

flags: build
	./bin/ara726 flags

simular: build
	./bin/ara726 simular --populacao 1000

serve: build
	./bin/ara726 serve

grafico: build
	./bin/ara726 grafico assets/grafico.svg

assets:
	python3 tools/make_assets.py

check: test grafico
	./bin/ara726 grafico /tmp/grafico-726.svg
	diff assets/grafico.svg /tmp/grafico-726.svg

clean:
	cargo clean
