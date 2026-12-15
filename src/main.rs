//! CLI do ARA 726 · Feature Flags: demo, flags, avaliar, simular,
//! grafico, serve, --version/--help.

use std::process::ExitCode;

use ara726::exemplo::{config_demo, usuarios_demo, POPULACAO_DEMO};
use ara726::grafico::grafico_svg;
use ara726::nucleo::{avaliar, config_de_json, fmt1, simular, Config, Usuario};
use ara726::web::{servir, PORTA_PADRAO};

const VERSAO: &str = "ara726 1.0.0";

const AJUDA: &str = "\
ARA 726 · Feature Flags — cada lançamento no seu disjuntor
Lançamentos graduais 100% locais: rollout determinístico por hash
FNV-1a (bucket 0–99 de flag:usuário), regras por segmento/atributo,
kill-switch por flag e botão de pânico global. Avaliação explicada.

Uso:
  ara726 demo                  painel de demonstração fixo (6 flags, 4 usuários)
  ara726 flags [--arquivo F]   lista as flags da configuração
  ara726 avaliar --flag X --usuario Y [opções]
                               avalia uma flag para um usuário, com o motivo
  ara726 simular [--populacao N] [--flag X] [--arquivo F]
                               simula N usuários sintéticos (padrão 1000)
  ara726 grafico [caminho]     gera o SVG da simulação (padrão: assets/grafico.svg)
  ara726 serve [porta]         painel em http://127.0.0.1:7260/
  ara726 --version             versão
  ara726 --help                esta ajuda

Opções de avaliar:
  --segmento S         segmento do usuário (ex.: beta, interno, publico)
  --atributo k=v       atributo do usuário (pode repetir, ex.: plano=pro)
  --arquivo F          lê as flags de um JSON (formato de exemplo/flags.json)
  --panico             avalia como se o botão de pânico estivesse acionado

Exemplos:
  ara726 avaliar --flag novo-checkout --usuario ana --segmento beta --atributo plano=pro
  ara726 avaliar --flag pagamento-pix --usuario bruno --segmento publico
  ara726 simular --populacao 1000
  ara726 avaliar --flag modo-escuro --usuario ana --panico

Nada sai da sua máquina: o servidor escuta só em 127.0.0.1 e não há rede,
contas nem telemetria. Sem crates externas — só a stdlib do Rust.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let comando = args.first().map(|s| s.as_str()).unwrap_or("--help");
    match comando {
        "demo" => {
            print!("{}", relatorio_demo());
            ExitCode::SUCCESS
        }
        "flags" => match carregar_config(&args[1..]) {
            Ok(cfg) => {
                print!("{}", relatorio_flags(&cfg));
                ExitCode::SUCCESS
            }
            Err(c) => c,
        },
        "avaliar" => avaliar_cli(&args[1..]),
        "simular" => simular_cli(&args[1..]),
        "grafico" => {
            let caminho = args.get(1).cloned().unwrap_or_else(|| "assets/grafico.svg".to_string());
            match std::fs::write(&caminho, grafico_svg()) {
                Ok(()) => {
                    println!("gráfico gravado em {}", caminho);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("não consegui gravar {}: {}", caminho, e);
                    ExitCode::from(2)
                }
            }
        }
        "serve" => {
            let porta = match args.get(1) {
                None => PORTA_PADRAO,
                Some(p) => match p.parse::<u16>() {
                    Ok(p) => p,
                    Err(_) => {
                        eprintln!("porta inválida: {} (padrão {})", p, PORTA_PADRAO);
                        return ExitCode::from(2);
                    }
                },
            };
            match servir(porta) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("não consegui abrir o painel em 127.0.0.1:{}: {}", porta, e);
                    ExitCode::from(2)
                }
            }
        }
        "--version" | "version" | "-V" => {
            println!("{}", VERSAO);
            ExitCode::SUCCESS
        }
        "help" | "--help" | "-h" => {
            println!("{}", AJUDA);
            ExitCode::SUCCESS
        }
        outro => {
            eprintln!("comando desconhecido: {}\n\n{}", outro, AJUDA);
            ExitCode::from(2)
        }
    }
}

fn relatorio_flags(cfg: &Config) -> String {
    let mut s = format!(
        "Painel: {} flags · pânico global {}\n",
        cfg.flags.len(),
        if cfg.panico_global { "ACIONADO" } else { "normal" }
    );
    for f in &cfg.flags {
        let estado = if f.kill {
            "KILL-SWITCH"
        } else if f.ligada {
            "ligada"
        } else {
            "desligada"
        };
        s.push_str(&format!(
            "  {:<18} {:<11} rollout {:>3}%  segmentos [{}]  atributos [{}]  — {}\n",
            f.nome,
            estado,
            f.rollout,
            f.segmentos.join(", "),
            f.atributos.iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join(", "),
            f.descricao
        ));
    }
    s
}

fn relatorio_demo() -> String {
    let cfg = config_demo();
    let mut s = String::new();
    s.push_str("ARA 726 · Feature Flags — painel de demonstração\n");
    s.push_str(&relatorio_flags(&cfg));
    s.push_str("\nAvaliações (usuários fixos da demo):\n");
    for u in usuarios_demo() {
        let seg = u.segmento.as_deref().unwrap_or("-");
        let plano = u.atributos.get("plano").map(|v| v.as_str()).unwrap_or("-");
        s.push_str(&format!("  {} (segmento {}, plano {}):\n", u.id, seg, plano));
        for f in &cfg.flags {
            let a = avaliar(&cfg, &f.nome, &u).expect("flag da demo");
            s.push_str(&format!(
                "    {:<18} {}  bucket {:>2}  motivo {}\n",
                a.flag,
                if a.ativa { "ATIVA    " } else { "desligada" },
                a.bucket,
                a.motivo
            ));
        }
    }
    s.push_str(&format!(
        "\nSimulação local de {} usuários sintéticos (usuario-0001…usuario-{:04}, sem segmento):\n",
        POPULACAO_DEMO, POPULACAO_DEMO
    ));
    for f in &cfg.flags {
        let sim = simular(&cfg, &f.nome, POPULACAO_DEMO).expect("flag da demo");
        s.push_str(&format!(
            "  {:<18} rollout {:>3}%  dentro {}/{} ({}%)\n",
            sim.flag,
            sim.rollout,
            sim.ativas,
            sim.populacao,
            fmt1(sim.percentual())
        ));
    }
    // o pânico, demonstrado: mesmo a ana (beta+pro) cai
    let mut panico = cfg.clone();
    panico.panico_global = true;
    let ana = &usuarios_demo()[0];
    let a = avaliar(&panico, "novo-checkout", ana).expect("flag da demo");
    s.push_str(&format!(
        "\nBotão de pânico: com ele acionado, novo-checkout para ana fica {} (motivo {}).\n",
        if a.ativa { "ATIVA" } else { "desligada" },
        a.motivo
    ));
    s
}

/// Procura `--arquivo F` nos argumentos; sem ele, usa a config da demo.
fn carregar_config(args: &[String]) -> Result<Config, ExitCode> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--arquivo" {
            let caminho = args.get(i + 1).ok_or_else(|| {
                eprintln!("--arquivo pede o caminho do JSON de flags");
                ExitCode::from(2)
            })?;
            let texto = std::fs::read_to_string(caminho).map_err(|e| {
                eprintln!("não consegui ler {}: {}", caminho, e);
                ExitCode::from(2)
            })?;
            return config_de_json(&texto).map_err(|e| {
                eprintln!("configuração inválida em {}: {}", caminho, e);
                ExitCode::from(2)
            });
        }
        i += 1;
    }
    Ok(config_demo())
}

fn avaliar_cli(args: &[String]) -> ExitCode {
    let mut flag: Option<String> = None;
    let mut usuario_id: Option<String> = None;
    let mut segmento: Option<String> = None;
    let mut atributos: Vec<(String, String)> = Vec::new();
    let mut panico = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--flag" => flag = args.get(i + 1).cloned(),
            "--usuario" => usuario_id = args.get(i + 1).cloned(),
            "--segmento" => segmento = args.get(i + 1).cloned(),
            "--atributo" => match args.get(i + 1).and_then(|v| v.split_once('=')) {
                Some((k, v)) => atributos.push((k.to_string(), v.to_string())),
                None => {
                    eprintln!("--atributo pede chave=valor, ex.: --atributo plano=pro");
                    return ExitCode::from(2);
                }
            },
            "--arquivo" => {} // tratado por carregar_config; só pula o valor
            "--panico" => {
                panico = true;
                i += 1;
                continue;
            }
            outro => {
                eprintln!("opção desconhecida: {}\n\n{}", outro, AJUDA);
                return ExitCode::from(2);
            }
        }
        i += 2;
    }
    let (flag, usuario_id) = match (flag, usuario_id) {
        (Some(f), Some(u)) => (f, u),
        _ => {
            eprintln!("informe --flag X e --usuario Y\n\n{}", AJUDA);
            return ExitCode::from(2);
        }
    };
    let mut cfg = match carregar_config(args) {
        Ok(c) => c,
        Err(c) => return c,
    };
    if panico {
        cfg.panico_global = true;
    }
    let mut usuario = Usuario::novo(&usuario_id);
    if let Some(seg) = segmento {
        usuario = usuario.com_segmento(&seg);
    }
    for (k, v) in atributos {
        usuario = usuario.com_atributo(&k, &v);
    }
    match avaliar(&cfg, &flag, &usuario) {
        Ok(a) => {
            println!(
                "{} para {}: {} (bucket {}, rollout {}%, motivo {})",
                a.flag,
                a.usuario,
                if a.ativa { "ATIVA" } else { "desligada" },
                a.bucket,
                a.rollout,
                a.motivo
            );
            println!("  {}", a.explicacao);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("avaliação recusada: {}", e);
            ExitCode::from(2)
        }
    }
}

fn simular_cli(args: &[String]) -> ExitCode {
    let mut populacao: u32 = POPULACAO_DEMO;
    let mut flag: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--populacao" => match args.get(i + 1).and_then(|v| v.parse::<u32>().ok()) {
                Some(n) if n > 0 => populacao = n,
                _ => {
                    eprintln!("--populacao pede um inteiro positivo, ex.: --populacao 1000");
                    return ExitCode::from(2);
                }
            },
            "--flag" => flag = args.get(i + 1).cloned(),
            "--arquivo" => {}
            outro => {
                eprintln!("opção desconhecida: {}\n\n{}", outro, AJUDA);
                return ExitCode::from(2);
            }
        }
        i += 2;
    }
    let cfg = match carregar_config(args) {
        Ok(c) => c,
        Err(c) => return c,
    };
    let nomes: Vec<String> = match flag {
        Some(f) => vec![f],
        None => cfg.flags.iter().map(|f| f.nome.clone()).collect(),
    };
    println!(
        "Simulação local de {} usuários sintéticos (usuario-0001…usuario-{:04}, sem segmento/atributos):",
        populacao, populacao
    );
    for nome in nomes {
        match simular(&cfg, &nome, populacao) {
            Ok(sim) => {
                let faixas: Vec<String> = sim.faixas.iter().map(|n| n.to_string()).collect();
                println!(
                    "  {:<18} rollout {:>3}%  dentro {}/{} ({}%)  faixas de bucket [{}]",
                    sim.flag,
                    sim.rollout,
                    sim.ativas,
                    sim.populacao,
                    fmt1(sim.percentual()),
                    faixas.join(" ")
                );
            }
            Err(e) => {
                eprintln!("simulação recusada: {}", e);
                return ExitCode::from(2);
            }
        }
    }
    ExitCode::SUCCESS
}
