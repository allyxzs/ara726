//! ARA 726 · Feature Flags — lançamentos graduais 100% locais.
//!
//! Rollout percentual determinístico (hash FNV-1a de `flag:usuário`,
//! bucket 0–99), regras por segmento/atributo, kill-switch por flag e
//! botão de pânico global, avaliação sempre explicada e simulação de
//! população. Só stdlib: nenhuma crate externa, nenhuma rede (o servidor
//! escuta apenas em 127.0.0.1).

pub mod exemplo;
pub mod grafico;
pub mod json;
pub mod nucleo;
pub mod web;
