# Changelog

## 1.0.0 — 2026-12-15

- Lançamento do ARA 726 · Feature Flags: painel de disjuntores local
  (127.0.0.1:7260) com alavanca vermelha de emergência.
- Núcleo em Rust só com stdlib (sem crates): rollout percentual
  determinístico por hash FNV-1a de `flag:usuário` (bucket 0–99),
  regras por segmento e atributo, kill-switch por flag e botão de
  pânico global, sempre com avaliação explicada (motivo).
- Parser JSON próprio mínimo para `exemplo/flags.json` e para o corpo
  de `POST /api/avaliar`.
- CLI: `demo`, `flags`, `avaliar`, `simular`, `grafico`, `serve`,
  `--version`/`--help`.
- API local: `GET /`, `GET /api/health`, `GET /api/demo`,
  `POST /api/avaliar`.
- Simulação de população sintética determinística e gráfico SVG
  gerado pelo próprio código.
