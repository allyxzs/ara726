//! Núcleo do ARA 726: flags, rollout determinístico por FNV-1a,
//! regras de segmento/atributo, kill-switches e simulação de população.
//!
//! Ordem de decisão de `avaliar` (a primeira que bate vence, e o motivo
//! sai junto — avaliação sempre explicada):
//! 1. pânico global ligado        → desligada (`panico-global`)
//! 2. kill-switch da flag          → desligada (`kill-switch`)
//! 3. disjuntor da flag desligado  → desligada (`flag-desligada`)
//! 4. segmento do usuário na lista → ligada (`segmento:<nome>`)
//! 5. atributo casa com uma regra  → ligada (`atributo:<chave>=<valor>`)
//! 6. bucket < rollout             → ligada (`rollout`); senão desligada
//!    (`fora-do-rollout`)

use std::collections::BTreeMap;

use crate::json::{self, Valor};

#[derive(Debug, Clone, PartialEq)]
pub struct Flag {
    pub nome: String,
    pub descricao: String,
    pub ligada: bool,
    /// Percentual de lançamento gradual, 0–100.
    pub rollout: u8,
    /// Kill-switch individual: derruba a flag na hora, sem apagar a config.
    pub kill: bool,
    /// Segmentos liberados de imediato (independente do rollout).
    pub segmentos: Vec<String>,
    /// Regras atributo=valor que liberam de imediato.
    pub atributos: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Config {
    /// Botão de pânico: derruba TODAS as flags de uma vez.
    pub panico_global: bool,
    pub flags: Vec<Flag>,
}

impl Config {
    pub fn flag(&self, nome: &str) -> Option<&Flag> {
        self.flags.iter().find(|f| f.nome == nome)
    }
    pub fn flag_mut(&mut self, nome: &str) -> Option<&mut Flag> {
        self.flags.iter_mut().find(|f| f.nome == nome)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Usuario {
    pub id: String,
    pub segmento: Option<String>,
    pub atributos: BTreeMap<String, String>,
}

impl Usuario {
    pub fn novo(id: &str) -> Self {
        Usuario { id: id.to_string(), segmento: None, atributos: BTreeMap::new() }
    }
    pub fn com_segmento(mut self, segmento: &str) -> Self {
        self.segmento = Some(segmento.to_string());
        self
    }
    pub fn com_atributo(mut self, chave: &str, valor: &str) -> Self {
        self.atributos.insert(chave.to_string(), valor.to_string());
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Avaliacao {
    pub flag: String,
    pub usuario: String,
    /// Bucket determinístico 0–99 do par flag+usuário.
    pub bucket: u8,
    pub rollout: u8,
    pub ativa: bool,
    /// Código curto do motivo (ver ordem de decisão no topo do módulo).
    pub motivo: String,
    /// Explicação em português, pronta para mostrar.
    pub explicacao: String,
}

/// Hash FNV-1a de 64 bits — simples, estável entre execuções e versões.
pub fn fnv1a(dados: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in dados {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Bucket 0–99 do par flag+usuário. Mesmo par, mesmo bucket, para sempre:
/// subir o rollout de 10 para 25 só ADICIONA usuários, nunca tira quem já
/// entrou (buckets 0–9 continuam dentro).
pub fn bucket(flag: &str, usuario: &str) -> u8 {
    (fnv1a(format!("{}:{}", flag, usuario).as_bytes()) % 100) as u8
}

pub fn avaliar(config: &Config, nome_flag: &str, usuario: &Usuario) -> Result<Avaliacao, String> {
    let flag = config
        .flag(nome_flag)
        .ok_or_else(|| format!("flag desconhecida: {}", nome_flag))?;
    let b = bucket(&flag.nome, &usuario.id);
    let base = |ativa: bool, motivo: &str, explicacao: String| Avaliacao {
        flag: flag.nome.clone(),
        usuario: usuario.id.clone(),
        bucket: b,
        rollout: flag.rollout,
        ativa,
        motivo: motivo.to_string(),
        explicacao,
    };
    if config.panico_global {
        return Ok(base(false, "panico-global",
            "botão de pânico acionado: todas as flags caem, sem exceção".to_string()));
    }
    if flag.kill {
        return Ok(base(false, "kill-switch",
            format!("kill-switch da flag {} acionado: derrubada na hora", flag.nome)));
    }
    if !flag.ligada {
        return Ok(base(false, "flag-desligada",
            format!("disjuntor da flag {} está desligado", flag.nome)));
    }
    if let Some(seg) = &usuario.segmento {
        if flag.segmentos.iter().any(|s| s == seg) {
            return Ok(base(true, &format!("segmento:{}", seg),
                format!("segmento '{}' está na lista de liberação imediata", seg)));
        }
    }
    for (chave, valor) in &flag.atributos {
        if usuario.atributos.get(chave) == Some(valor) {
            return Ok(base(true, &format!("atributo:{}={}", chave, valor),
                format!("atributo {}={} casa com a regra de liberação", chave, valor)));
        }
    }
    if b < flag.rollout {
        Ok(base(true, "rollout",
            format!("bucket {} < rollout {}%: dentro do lançamento gradual", b, flag.rollout)))
    } else {
        Ok(base(false, "fora-do-rollout",
            format!("bucket {} ≥ rollout {}%: ainda fora do lançamento gradual", b, flag.rollout)))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Simulacao {
    pub flag: String,
    pub rollout: u8,
    pub populacao: u32,
    pub ativas: u32,
    /// Histograma de buckets em 10 faixas de 10 (0–9, 10–19, …, 90–99).
    pub faixas: [u32; 10],
}

impl Simulacao {
    pub fn percentual(&self) -> f64 {
        if self.populacao == 0 { 0.0 } else { self.ativas as f64 * 100.0 / self.populacao as f64 }
    }
}

/// Simula `populacao` usuários sintéticos determinísticos
/// (`usuario-0001`…`usuario-N`, sem segmento/atributos) e conta quantos
/// caem dentro da flag. É simulação local rotulada: nenhum dado real.
pub fn simular(config: &Config, nome_flag: &str, populacao: u32) -> Result<Simulacao, String> {
    let flag = config
        .flag(nome_flag)
        .ok_or_else(|| format!("flag desconhecida: {}", nome_flag))?;
    let mut ativas = 0u32;
    let mut faixas = [0u32; 10];
    for i in 1..=populacao {
        let id = format!("usuario-{:04}", i);
        let b = bucket(&flag.nome, &id);
        faixas[(b / 10) as usize] += 1;
        let u = Usuario::novo(&id);
        if avaliar(config, nome_flag, &u)?.ativa {
            ativas += 1;
        }
    }
    Ok(Simulacao { flag: flag.nome.clone(), rollout: flag.rollout, populacao, ativas, faixas })
}

/// Lê uma configuração do formato JSON documentado em `exemplo/flags.json`:
/// `{ "panico_global": false, "flags": [ { "nome": ..., "descricao": ...,
/// "ligada": true, "rollout": 25, "kill": false, "segmentos": ["beta"],
/// "atributos": {"plano": "pro"} } ] }`.
/// Campos omitidos assumem o padrão seguro: ligada=false? Não — o padrão
/// documentado é ligada=true, rollout=0, kill=false, sem regras: uma flag
/// nova nasce sem liberar ninguém até o rollout subir.
pub fn config_de_json(texto: &str) -> Result<Config, String> {
    let raiz = json::analisar(texto)?;
    let mut config = Config {
        panico_global: raiz.get("panico_global").and_then(|v| v.bool()).unwrap_or(false),
        flags: Vec::new(),
    };
    let lista = raiz
        .get("flags")
        .and_then(|v| v.lista())
        .ok_or("JSON sem lista \"flags\"")?;
    for item in lista {
        let nome = item
            .get("nome")
            .and_then(|v| v.texto())
            .ok_or("flag sem \"nome\"")?
            .to_string();
        if nome.is_empty() || nome.chars().any(|c| c.is_whitespace()) {
            return Err(format!("nome de flag inválido: {:?}", nome));
        }
        if config.flag(&nome).is_some() {
            return Err(format!("flag duplicada: {}", nome));
        }
        let rollout_bruto = item.get("rollout").and_then(|v| v.numero()).unwrap_or(0.0);
        if !(0.0..=100.0).contains(&rollout_bruto) || rollout_bruto.fract() != 0.0 {
            return Err(format!("rollout da flag {} deve ser inteiro 0–100 (veio {})", nome, rollout_bruto));
        }
        let segmentos = match item.get("segmentos") {
            Some(Valor::Lista(l)) => l
                .iter()
                .map(|v| v.texto().map(|s| s.to_string()).ok_or("segmento deve ser texto"))
                .collect::<Result<Vec<_>, _>>()?,
            Some(_) => return Err(format!("\"segmentos\" da flag {} deve ser lista", nome)),
            None => Vec::new(),
        };
        let atributos = match item.get("atributos") {
            Some(Valor::Objeto(m)) => m
                .iter()
                .map(|(k, v)| {
                    v.texto()
                        .map(|s| (k.clone(), s.to_string()))
                        .ok_or("valor de atributo deve ser texto")
                })
                .collect::<Result<Vec<_>, _>>()?,
            Some(_) => return Err(format!("\"atributos\" da flag {} deve ser objeto", nome)),
            None => Vec::new(),
        };
        config.flags.push(Flag {
            nome,
            descricao: item.get("descricao").and_then(|v| v.texto()).unwrap_or("").to_string(),
            ligada: item.get("ligada").and_then(|v| v.bool()).unwrap_or(true),
            rollout: rollout_bruto as u8,
            kill: item.get("kill").and_then(|v| v.bool()).unwrap_or(false),
            segmentos,
            atributos,
        });
    }
    Ok(config)
}

pub fn fmt1(v: f64) -> String {
    format!("{:.1}", v).replace('.', ",")
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::exemplo::config_demo;

    #[test]
    fn bucket_deterministico_e_na_faixa() {
        for u in ["ana", "bruno", "usuario-0001", ""] {
            let b = bucket("novo-checkout", u);
            assert!(b < 100);
            assert_eq!(b, bucket("novo-checkout", u));
        }
        // flags diferentes embaralham o mesmo usuário de forma independente
        assert_ne!(bucket("novo-checkout", "ana"), bucket("busca-ia", "ana"));
    }

    #[test]
    fn subir_rollout_nunca_tira_quem_entrou() {
        let mut cfg = config_demo();
        for rollout in [0u8, 10, 25, 50, 100] {
            cfg.flag_mut("novo-checkout").unwrap().rollout = rollout;
            for i in 1..=200 {
                let u = Usuario::novo(&format!("usuario-{:04}", i));
                let a = avaliar(&cfg, "novo-checkout", &u).unwrap();
                assert_eq!(a.ativa, a.bucket < rollout);
            }
        }
    }

    #[test]
    fn ordem_de_decisao_completa() {
        let cfg = config_demo();
        let ana = Usuario::novo("ana").com_segmento("beta").com_atributo("plano", "pro");
        let a = avaliar(&cfg, "novo-checkout", &ana).unwrap();
        assert!(a.ativa && a.motivo == "segmento:beta");
        let carla = Usuario::novo("carla").com_segmento("publico").com_atributo("plano", "pro");
        let a = avaliar(&cfg, "novo-checkout", &carla).unwrap();
        assert!(a.ativa && a.motivo == "atributo:plano=pro");
        // kill-switch vence segmento
        let a = avaliar(&cfg, "experimento-preco", &ana).unwrap();
        assert!(!a.ativa && a.motivo == "kill-switch");
        // flag desligada
        let a = avaliar(&cfg, "relatorio-legado", &ana).unwrap();
        assert!(!a.ativa && a.motivo == "flag-desligada");
        // pânico vence tudo, até segmento liberado e rollout 100
        let mut panico = cfg.clone();
        panico.panico_global = true;
        for f in ["novo-checkout", "modo-escuro"] {
            let a = avaliar(&panico, f, &ana).unwrap();
            assert!(!a.ativa && a.motivo == "panico-global");
        }
        assert!(avaliar(&cfg, "nao-existe", &ana).is_err());
    }

    #[test]
    fn simulacao_bate_com_rollout() {
        let cfg = config_demo();
        let s = simular(&cfg, "busca-ia", 1000).unwrap();
        assert_eq!(s.faixas.iter().sum::<u32>(), 1000);
        // rollout 50 sobre 1000 buckets uniformes: perto de metade
        assert!((430..=570).contains(&s.ativas), "ativas={}", s.ativas);
        let s = simular(&cfg, "modo-escuro", 1000).unwrap();
        assert_eq!(s.ativas, 1000);
        let s = simular(&cfg, "experimento-preco", 1000).unwrap();
        assert_eq!(s.ativas, 0);
    }

    #[test]
    fn config_json_valida_e_rejeita() {
        let cfg = config_de_json(r#"{"flags":[{"nome":"x","rollout":10}]}"#).unwrap();
        assert_eq!(cfg.flags[0].rollout, 10);
        assert!(cfg.flags[0].ligada && !cfg.panico_global);
        assert!(config_de_json(r#"{"flags":[{"nome":"x","rollout":101}]}"#).is_err());
        assert!(config_de_json(r#"{"flags":[{"nome":"x"},{"nome":"x"}]}"#).is_err());
        assert!(config_de_json(r#"{}"#).is_err());
    }
}
