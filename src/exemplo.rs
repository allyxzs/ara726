//! Configuração e usuários fixos da demonstração — os mesmos de
//! `exemplo/flags.json`, embutidos para a demo ser determinística e
//! offline em qualquer pasta.

use crate::nucleo::{config_de_json, Config, Usuario};

pub const FLAGS_JSON: &str = include_str!("../exemplo/flags.json");

pub fn config_demo() -> Config {
    config_de_json(FLAGS_JSON).expect("exemplo/flags.json embutido deve ser válido")
}

/// Usuários fixos avaliados na demo, nesta ordem.
pub fn usuarios_demo() -> Vec<Usuario> {
    vec![
        Usuario::novo("ana").com_segmento("beta").com_atributo("plano", "pro"),
        Usuario::novo("bruno").com_segmento("publico").com_atributo("plano", "free"),
        Usuario::novo("carla").com_segmento("publico").com_atributo("plano", "pro"),
        Usuario::novo("diego").com_segmento("interno").com_atributo("plano", "free"),
    ]
}

pub const POPULACAO_DEMO: u32 = 1000;
