//! Integração: núcleo + CLI (binário) + servidor em socket de verdade.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;

use ara726::exemplo::{config_demo, usuarios_demo, FLAGS_JSON};
use ara726::nucleo::{avaliar, bucket, config_de_json, simular, Usuario};
use ara726::web::servir_em;

#[test]
fn exemplo_embutido_e_valido_e_completo() {
    let cfg = config_de_json(FLAGS_JSON).unwrap();
    assert_eq!(cfg.flags.len(), 6);
    assert!(!cfg.panico_global);
    assert_eq!(config_demo().flags.len(), 6);
}

#[test]
fn demo_tem_os_motivos_esperados() {
    let cfg = config_demo();
    let usuarios = usuarios_demo();
    let ana = &usuarios[0];
    let diego = &usuarios[3];
    assert_eq!(avaliar(&cfg, "novo-checkout", ana).unwrap().motivo, "segmento:beta");
    assert_eq!(avaliar(&cfg, "busca-ia", diego).unwrap().motivo, "segmento:interno");
    assert!(avaliar(&cfg, "modo-escuro", ana).unwrap().ativa);
    assert_eq!(avaliar(&cfg, "relatorio-legado", ana).unwrap().motivo, "flag-desligada");
    assert_eq!(avaliar(&cfg, "experimento-preco", ana).unwrap().motivo, "kill-switch");
}

#[test]
fn bucket_estavel_entre_chamadas() {
    // valores conferíveis: o mesmo par sempre no mesmo bucket 0–99
    for (flag, usuario) in [("novo-checkout", "ana"), ("pagamento-pix", "bruno"), ("busca-ia", "diego")] {
        let b = bucket(flag, usuario);
        assert!(b < 100);
        assert_eq!(b, bucket(flag, usuario));
    }
}

#[test]
fn simulacao_da_demo_coerente() {
    let cfg = config_demo();
    for f in &cfg.flags {
        let s = simular(&cfg, &f.nome, 1000).unwrap();
        assert_eq!(s.faixas.iter().sum::<u32>(), 1000);
        assert!(s.ativas <= 1000);
    }
    assert_eq!(simular(&cfg, "modo-escuro", 1000).unwrap().ativas, 1000);
    assert_eq!(simular(&cfg, "relatorio-legado", 1000).unwrap().ativas, 0);
    assert_eq!(simular(&cfg, "experimento-preco", 1000).unwrap().ativas, 0);
}

#[test]
fn usuario_sem_segmento_cai_no_rollout() {
    let cfg = config_demo();
    let u = Usuario::novo("usuario-0001");
    let a = avaliar(&cfg, "pagamento-pix", &u).unwrap();
    assert_eq!(a.ativa, a.bucket < 10);
    assert!(a.motivo == "rollout" || a.motivo == "fora-do-rollout");
}

fn rodar_cli(args: &[&str]) -> (bool, String) {
    let saida = Command::new(env!("CARGO_BIN_EXE_ara726"))
        .args(args)
        .output()
        .expect("binário da CLI");
    (saida.status.success(), String::from_utf8_lossy(&saida.stdout).to_string())
}

#[test]
fn cli_demo_avaliar_simular_e_versao() {
    let (ok, demo) = rodar_cli(&["demo"]);
    assert!(ok);
    assert!(demo.contains("novo-checkout"));
    assert!(demo.contains("panico-global"));
    assert!(demo.contains("Simulação local de 1000"));
    // demo determinística: duas rodadas, mesmo texto
    let (_, demo2) = rodar_cli(&["demo"]);
    assert_eq!(demo, demo2);

    let (ok, saida) = rodar_cli(&["avaliar", "--flag", "novo-checkout", "--usuario", "ana", "--segmento", "beta"]);
    assert!(ok);
    assert!(saida.contains("ATIVA"), "{}", saida);
    assert!(saida.contains("segmento:beta"), "{}", saida);

    let (ok, saida) = rodar_cli(&["avaliar", "--flag", "modo-escuro", "--usuario", "ana", "--panico"]);
    assert!(ok);
    assert!(saida.contains("desligada") && saida.contains("panico-global"), "{}", saida);

    let (ok, saida) = rodar_cli(&["simular", "--populacao", "100", "--flag", "busca-ia"]);
    assert!(ok);
    assert!(saida.contains("busca-ia"), "{}", saida);

    let (ok, saida) = rodar_cli(&["--version"]);
    assert!(ok && saida.contains("ara726 1.0.0"));
    let (ok, saida) = rodar_cli(&["--help"]);
    assert!(ok && saida.contains("avaliar"));
    let (ok, _) = rodar_cli(&["avaliar", "--flag", "nao-existe", "--usuario", "ana"]);
    assert!(!ok);
}

#[test]
fn servidor_responde_health_e_avaliar() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let porta = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let _ = servir_em(listener);
    });

    let pedir = |requisicao: &str| -> String {
        let mut s = TcpStream::connect(("127.0.0.1", porta)).unwrap();
        s.write_all(requisicao.as_bytes()).unwrap();
        let mut resposta = String::new();
        s.read_to_string(&mut resposta).unwrap();
        resposta
    };

    let r = pedir("GET /api/health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    assert!(r.contains("200"), "{}", r);
    assert!(r.contains("\"status\":\"ok\""), "{}", r);
    assert!(r.contains("\"porta\":7260"), "{}", r);

    let corpo = r#"{"flag":"novo-checkout","usuario":"ana","segmento":"beta"}"#;
    let r = pedir(&format!(
        "POST /api/avaliar HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        corpo.len(),
        corpo
    ));
    assert!(r.contains("\"ativa\":true"), "{}", r);
    assert!(r.contains("segmento:beta"), "{}", r);

    let r = pedir("GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    assert!(r.contains("PÂNICO"), "página do painel");
}
