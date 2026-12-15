//! Servidor local do painel de disjuntores: só 127.0.0.1, só stdlib.
//! `GET /` UI · `GET /api/health` · `GET /api/demo` · `POST /api/avaliar`.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use crate::exemplo::{config_demo, usuarios_demo, POPULACAO_DEMO};
use crate::json::{self, Valor};
use crate::nucleo::{avaliar, simular, Avaliacao, Config, Usuario};

pub const PORTA_PADRAO: u16 = 7260;

pub fn servir(porta: u16) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", porta))?;
    println!("ARA 726 · Feature Flags — painel de disjuntores em http://127.0.0.1:{}/", porta);
    println!("Só localhost, sem rede externa. Ctrl+C para desligar o painel.");
    servir_em(listener)
}

pub fn servir_em(listener: TcpListener) -> std::io::Result<()> {
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                let _ = atender(s);
            }
            Err(_) => continue,
        }
    }
    Ok(())
}

fn atender(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    // lê até o fim dos cabeçalhos e, havendo corpo, até completar o tamanho
    let mut corpo_esperado: Option<usize> = None;
    loop {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        let texto = String::from_utf8_lossy(&buf);
        if let Some(fim) = texto.find("\r\n\r\n") {
            if corpo_esperado.is_none() {
                corpo_esperado = Some(
                    texto[..fim]
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            if k.trim().eq_ignore_ascii_case("content-length") {
                                v.trim().parse::<usize>().ok()
                            } else {
                                None
                            }
                        })
                        .unwrap_or(0),
                );
            }
            if buf.len() >= fim + 4 + corpo_esperado.unwrap_or(0) {
                break;
            }
        }
        if buf.len() > 1_000_000 {
            break;
        }
    }
    let texto = String::from_utf8_lossy(&buf).to_string();
    let mut partes = texto.splitn(2, "\r\n\r\n");
    let cabecalho = partes.next().unwrap_or("");
    let corpo = partes.next().unwrap_or("");
    let mut linha = cabecalho.lines().next().unwrap_or("").split_whitespace();
    let metodo = linha.next().unwrap_or("GET");
    let caminho = linha.next().unwrap_or("/");
    let (status, tipo, resposta) = responder(metodo, caminho, corpo);
    let razao = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "OK",
    };
    let saida = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        razao,
        tipo,
        resposta.len(),
        resposta
    );
    stream.write_all(saida.as_bytes())?;
    stream.flush()
}

/// Roteador puro (testável sem socket).
pub fn responder(metodo: &str, caminho: &str, corpo: &str) -> (u16, &'static str, String) {
    let rota = caminho.split('?').next().unwrap_or("/");
    match (metodo, rota) {
        ("GET", "/") => (200, "text/html; charset=utf-8", pagina()),
        ("GET", "/api/health") => (
            200,
            "application/json; charset=utf-8",
            format!("{{\"status\":\"ok\",\"agente\":\"ara726\",\"porta\":{}}}", PORTA_PADRAO),
        ),
        ("GET", "/api/demo") => (200, "application/json; charset=utf-8", demo_json()),
        ("POST", "/api/avaliar") => match avaliar_json(corpo) {
            Ok(j) => (200, "application/json; charset=utf-8", j),
            Err((status, msg)) => (
                status,
                "application/json; charset=utf-8",
                format!("{{\"erro\":\"{}\"}}", json::escapar(&msg)),
            ),
        },
        ("GET", _) => (404, "application/json; charset=utf-8", "{\"erro\":\"rota não encontrada\"}".to_string()),
        _ => (405, "application/json; charset=utf-8", "{\"erro\":\"método não permitido\"}".to_string()),
    }
}

pub fn avaliacao_json(a: &Avaliacao) -> String {
    format!(
        "{{\"flag\":\"{}\",\"usuario\":\"{}\",\"bucket\":{},\"rollout\":{},\"ativa\":{},\"motivo\":\"{}\",\"explicacao\":\"{}\"}}",
        json::escapar(&a.flag),
        json::escapar(&a.usuario),
        a.bucket,
        a.rollout,
        a.ativa,
        json::escapar(&a.motivo),
        json::escapar(&a.explicacao)
    )
}

fn flag_json(cfg: &Config, nome: &str) -> String {
    let f = cfg.flag(nome).expect("flag existe");
    let segmentos: Vec<String> = f.segmentos.iter().map(|s| format!("\"{}\"", json::escapar(s))).collect();
    let atributos: Vec<String> = f
        .atributos
        .iter()
        .map(|(k, v)| format!("\"{}\":\"{}\"", json::escapar(k), json::escapar(v)))
        .collect();
    format!(
        "{{\"nome\":\"{}\",\"descricao\":\"{}\",\"ligada\":{},\"rollout\":{},\"kill\":{},\"segmentos\":[{}],\"atributos\":{{{}}}}}",
        json::escapar(&f.nome),
        json::escapar(&f.descricao),
        f.ligada,
        f.rollout,
        f.kill,
        segmentos.join(","),
        atributos.join(",")
    )
}

pub fn demo_json() -> String {
    let cfg = config_demo();
    let flags: Vec<String> = cfg.flags.iter().map(|f| flag_json(&cfg, &f.nome)).collect();
    let mut avaliacoes = Vec::new();
    for u in usuarios_demo() {
        for f in &cfg.flags {
            if let Ok(a) = avaliar(&cfg, &f.nome, &u) {
                avaliacoes.push(avaliacao_json(&a));
            }
        }
    }
    let simulacoes: Vec<String> = cfg
        .flags
        .iter()
        .map(|f| {
            let s = simular(&cfg, &f.nome, POPULACAO_DEMO).expect("flag da demo");
            format!(
                "{{\"flag\":\"{}\",\"rollout\":{},\"populacao\":{},\"ativas\":{},\"percentual\":{:.1}}}",
                json::escapar(&s.flag),
                s.rollout,
                s.populacao,
                s.ativas,
                s.percentual()
            )
        })
        .collect();
    format!(
        "{{\"agente\":\"ara726\",\"panico_global\":{},\"flags\":[{}],\"avaliacoes\":[{}],\"simulacoes\":[{}]}}",
        cfg.panico_global,
        flags.join(","),
        avaliacoes.join(","),
        simulacoes.join(",")
    )
}

/// POST /api/avaliar — corpo:
/// `{"flag":"novo-checkout","usuario":"ana","segmento":"beta",
///   "atributos":{"plano":"pro"},"panico":false,
///   "ligada":true,"kill":false,"rollout":25}`
/// Os quatro últimos são opcionais: sobrescrevem o estado da flag/painel
/// (é assim que as alavancas da UI conversam com a API).
fn avaliar_json(corpo: &str) -> Result<String, (u16, String)> {
    let v = json::analisar(corpo).map_err(|e| (400, format!("JSON inválido: {}", e)))?;
    let nome = v
        .get("flag")
        .and_then(|x| x.texto())
        .ok_or((400, "campo \"flag\" obrigatório".to_string()))?
        .to_string();
    let usuario_id = v
        .get("usuario")
        .and_then(|x| x.texto())
        .ok_or((400, "campo \"usuario\" obrigatório".to_string()))?
        .to_string();
    let mut cfg = config_demo();
    if cfg.flag(&nome).is_none() {
        return Err((404, format!("flag desconhecida: {}", nome)));
    }
    if let Some(p) = v.get("panico").and_then(|x| x.bool()) {
        cfg.panico_global = p;
    }
    {
        let f = cfg.flag_mut(&nome).expect("conferida acima");
        if let Some(b) = v.get("ligada").and_then(|x| x.bool()) {
            f.ligada = b;
        }
        if let Some(b) = v.get("kill").and_then(|x| x.bool()) {
            f.kill = b;
        }
        if let Some(n) = v.get("rollout").and_then(|x| x.numero()) {
            if !(0.0..=100.0).contains(&n) || n.fract() != 0.0 {
                return Err((400, "rollout deve ser inteiro 0–100".to_string()));
            }
            f.rollout = n as u8;
        }
    }
    let mut usuario = Usuario::novo(&usuario_id);
    if let Some(seg) = v.get("segmento").and_then(|x| x.texto()) {
        if !seg.is_empty() {
            usuario = usuario.com_segmento(seg);
        }
    }
    if let Some(Valor::Objeto(m)) = v.get("atributos") {
        for (k, valor) in m {
            if let Some(s) = valor.texto() {
                usuario = usuario.com_atributo(k, s);
            }
        }
    }
    let a = avaliar(&cfg, &nome, &usuario).map_err(|e| (400, e))?;
    Ok(avaliacao_json(&a))
}

fn pagina() -> String {
    PAGINA.to_string()
}

const PAGINA: &str = r#"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ARA 726 · Feature Flags — painel de disjuntores</title>
<style>
  * { box-sizing: border-box; }
  body { margin:0; min-height:100vh; background:#17191c radial-gradient(900px 500px at 50% -80px,#2c3138,#17191c);
    font-family: ui-monospace, "DejaVu Sans Mono", Menlo, monospace; color:#e6edf3; padding:26px 14px 40px; }
  .painel { max-width:1060px; margin:0 auto; background:linear-gradient(160deg,#454c54,#33383f 55%,#2b2f33);
    border:3px solid #101214; border-radius:18px; padding:26px 28px 30px; position:relative;
    box-shadow: inset 0 2px 0 #6b747e, inset 0 -3px 0 #1b1e21, 0 24px 50px rgba(0,0,0,.55); transition: box-shadow .3s; }
  .painel.panico { box-shadow: inset 0 0 0 4px #e5534b, 0 0 46px rgba(229,83,75,.55); }
  .parafuso { position:absolute; width:18px; height:18px; border-radius:50%; background:radial-gradient(circle at 35% 30%,#aeb7c2,#565e66 70%);
    box-shadow: inset 0 -2px 3px rgba(0,0,0,.6); }
  .parafuso::after { content:""; position:absolute; left:2px; right:2px; top:8px; height:2.5px; background:#22262a; transform:rotate(38deg); }
  .tl{top:12px;left:12px}.tr{top:12px;right:12px}.bl{bottom:12px;left:12px}.br{bottom:12px;right:12px}
  .placa { text-align:center; background:linear-gradient(#f2c14e,#d9a62e); color:#2a2007; border:2px solid #8a6a14;
    border-radius:6px; padding:8px 10px 7px; margin:2px 30px 18px; box-shadow: inset 0 1px 0 #ffe9a8, 0 2px 5px rgba(0,0,0,.4); }
  .placa h1 { margin:0; font-size:21px; letter-spacing:2.5px; }
  .placa p { margin:2px 0 0; font-size:12px; letter-spacing:.4px; }
  .grade { display:grid; grid-template-columns: 1fr 268px; gap:20px; }
  @media (max-width:760px){ .grade{grid-template-columns:1fr} }
  .fileira { display:grid; grid-template-columns:1fr 1fr; gap:12px; }
  @media (max-width:560px){ .fileira{grid-template-columns:1fr} }
  .disjuntor { background:linear-gradient(170deg,#22262a,#191c1f); border:2px solid #101214; border-radius:10px;
    padding:12px 14px; display:grid; grid-template-columns:44px 1fr; gap:12px; box-shadow: inset 0 1px 0 #3c434b; }
  .alavanca { width:40px; height:92px; border-radius:8px; border:2px solid #0c0e10; cursor:pointer; position:relative;
    background:linear-gradient(#101214,#1d2126); padding:0; }
  .alavanca .trilho { position:absolute; left:50%; top:8px; bottom:8px; width:8px; margin-left:-4px; border-radius:4px; background:#060708; }
  .alavanca .manete { position:absolute; left:5px; right:5px; height:34px; border-radius:6px; transition: top .16s ease;
    background:linear-gradient(#7d8791,#4b535c); border:1.5px solid #14171a; box-shadow:0 3px 5px rgba(0,0,0,.6); }
  .alavanca .manete::after { content:""; position:absolute; left:6px; right:6px; top:14px; height:5px; border-radius:2px; background:#e6edf3; }
  .alavanca.on .manete { top:7px; } .alavanca.off .manete { top:51px; }
  .alavanca.on .manete::after { background:#3fb950; } .alavanca.off .manete::after { background:#e5534b; }
  .etiqueta { font-size:13.5px; font-weight:bold; letter-spacing:.3px; display:flex; align-items:center; gap:8px; }
  .led { width:11px; height:11px; border-radius:50%; background:#3a3f45; box-shadow: inset 0 1px 2px #000; flex:none; }
  .led.aceso { background:#3fb950; box-shadow:0 0 10px #3fb950; }
  .led.apagado { background:#e5534b; box-shadow:0 0 7px rgba(229,83,75,.8); }
  .desc { font-size:11.5px; color:#9aa7b4; margin:3px 0 8px; min-height:28px; }
  .roll { font-size:11.5px; color:#c9d1d9; display:flex; align-items:center; gap:8px; }
  .roll input[type=range] { flex:1; accent-color:#f2c14e; }
  .roll b { color:#f2c14e; min-width:38px; text-align:right; }
  .motivo { font-size:11px; margin-top:7px; color:#8b949e; min-height:26px; }
  .motivo b { color:#e6edf3; }
  .kill { margin-top:6px; background:#2b1a19; color:#ff9d97; border:1.5px solid #7a2e2a; border-radius:5px;
    font:inherit; font-size:11px; padding:3px 9px; cursor:pointer; letter-spacing:.5px; }
  .kill.armado { background:#e5534b; color:#fff; border-color:#ffb4ae; font-weight:bold; }
  .coluna { display:flex; flex-direction:column; gap:14px; }
  .caixa { background:linear-gradient(170deg,#22262a,#191c1f); border:2px solid #101214; border-radius:10px; padding:14px; }
  .caixa h2 { margin:0 0 10px; font-size:12px; letter-spacing:2px; color:#f2c14e; }
  .caixa label { display:block; font-size:11.5px; color:#9aa7b4; margin:9px 0 4px; }
  .caixa select, .caixa input { width:100%; background:#101214; color:#e6edf3; border:1.5px solid #3c434b; border-radius:6px;
    font:inherit; font-size:13px; padding:6px 8px; }
  .emergencia { text-align:center; background:repeating-linear-gradient(45deg,#3a2c07 0 14px,#2b2f33 14px 28px);
    border:2px solid #101214; border-radius:10px; padding:12px; }
  .emergencia .interna { background:#1d2126; border-radius:8px; padding:14px 10px 12px; }
  .emergencia h2 { margin:0 0 4px; font-size:12px; letter-spacing:2.5px; color:#ff9d97; }
  .emergencia p { margin:0 0 10px; font-size:11px; color:#9aa7b4; }
  .panico-btn { width:118px; height:150px; border-radius:14px; border:3px solid #5c1712; cursor:pointer; position:relative;
    background:linear-gradient(#2b0f0d,#1d0a08); padding:0; }
  .panico-btn .trilho { position:absolute; left:50%; top:12px; bottom:12px; width:14px; margin-left:-7px; border-radius:7px; background:#060708; }
  .panico-btn .manete { position:absolute; left:14px; right:14px; height:58px; border-radius:10px; transition: top .2s ease;
    background:linear-gradient(#ff7b72,#c93a32 60%,#a52a24); border:2px solid #5c1712;
    box-shadow:0 6px 12px rgba(0,0,0,.65), inset 0 2px 0 #ffb4ae; color:#fff; font:inherit; font-weight:bold;
    font-size:15px; letter-spacing:1.5px; display:flex; align-items:center; justify-content:center; }
  .panico-btn:not(.acionado) .manete { top:12px; }
  .panico-btn.acionado .manete { top:80px; }
  .estado-panico { margin-top:10px; font-size:12px; font-weight:bold; letter-spacing:1px; color:#3fb950; }
  .estado-panico.acionado { color:#e5534b; }
  .rodape { margin-top:18px; text-align:center; font-size:11.5px; color:#8b949e; }
  .rodape code { color:#f2c14e; }
</style>
</head>
<body>
<main class="painel" id="painel">
  <span class="parafuso tl"></span><span class="parafuso tr"></span>
  <span class="parafuso bl"></span><span class="parafuso br"></span>
  <div class="placa">
    <h1>ARA 726 · FEATURE FLAGS</h1>
    <p>painel de disjuntores — lançamento gradual, segmento, kill-switch e pânico · 100% local</p>
  </div>
  <div class="grade">
    <section class="fileira" id="fileira" aria-label="Disjuntores das flags"></section>
    <aside class="coluna">
      <div class="caixa">
        <h2>QUEM ESTÁ NA TOMADA?</h2>
        <label for="usuario">usuário (o bucket nasce do nome)</label>
        <input id="usuario" value="ana" autocomplete="off">
        <label for="segmento">segmento</label>
        <select id="segmento">
          <option value="beta" selected>beta</option>
          <option value="interno">interno</option>
          <option value="publico">publico</option>
          <option value="">(nenhum)</option>
        </select>
        <label for="plano">atributo plano</label>
        <select id="plano">
          <option value="pro" selected>pro</option>
          <option value="free">free</option>
        </select>
        <p class="motivo">Troque o usuário e veja os LEDs: o mesmo nome cai sempre no mesmo bucket (FNV-1a de <b>flag:usuário</b>).</p>
      </div>
      <div class="emergencia">
        <div class="interna">
          <h2>EMERGÊNCIA</h2>
          <p>puxe a alavanca: todas as flags caem na hora</p>
          <button class="panico-btn" id="panico" aria-pressed="false" title="Botão de pânico global">
            <span class="trilho"></span><span class="manete">PÂNICO</span>
          </button>
          <div class="estado-panico" id="estado-panico">CIRCUITO NORMAL</div>
        </div>
      </div>
    </aside>
  </div>
  <p class="rodape">cada alavanca, slider e o pânico chamam <code>POST /api/avaliar</code> neste painel local (127.0.0.1:7260) — nada sai da máquina</p>
</main>
<script>
const estado = { flags: [], panico: false };
const $ = id => document.getElementById(id);

async function carregar() {
  const r = await fetch('/api/demo');
  const d = await r.json();
  estado.flags = d.flags;
  estado.panico = d.panico_global;
  montar();
  atualizar();
}

function montar() {
  const fileira = $('fileira');
  fileira.innerHTML = '';
  estado.flags.forEach((f, i) => {
    const div = document.createElement('div');
    div.className = 'disjuntor';
    div.innerHTML =
      '<button class="alavanca ' + (f.ligada ? 'on' : 'off') + '" data-i="' + i + '" aria-pressed="' + f.ligada + '" title="liga/desliga ' + f.nome + '">' +
        '<span class="trilho"></span><span class="manete"></span></button>' +
      '<div><div class="etiqueta"><span class="led" id="led-' + i + '"></span>' + f.nome + '</div>' +
      '<div class="desc">' + f.descricao + '</div>' +
      '<div class="roll">rollout <input type="range" min="0" max="100" step="1" value="' + f.rollout + '" data-roll="' + i + '"> <b id="rollv-' + i + '">' + f.rollout + '%</b></div>' +
      '<div class="motivo" id="motivo-' + i + '">avaliando…</div>' +
      '<button class="kill' + (f.kill ? ' armado' : '') + '" data-kill="' + i + '">' + (f.kill ? 'KILL-SWITCH ACIONADO' : 'kill-switch') + '</button></div>';
    fileira.appendChild(div);
  });
  fileira.querySelectorAll('.alavanca').forEach(b => b.addEventListener('click', () => {
    const f = estado.flags[+b.dataset.i];
    f.ligada = !f.ligada;
    b.className = 'alavanca ' + (f.ligada ? 'on' : 'off');
    b.setAttribute('aria-pressed', f.ligada);
    atualizar();
  }));
  fileira.querySelectorAll('[data-roll]').forEach(s => s.addEventListener('input', () => {
    const i = +s.dataset.roll;
    estado.flags[i].rollout = +s.value;
    $('rollv-' + i).textContent = s.value + '%';
    atualizar();
  }));
  fileira.querySelectorAll('[data-kill]').forEach(b => b.addEventListener('click', () => {
    const f = estado.flags[+b.dataset.kill];
    f.kill = !f.kill;
    b.className = 'kill' + (f.kill ? ' armado' : '');
    b.textContent = f.kill ? 'KILL-SWITCH ACIONADO' : 'kill-switch';
    atualizar();
  }));
}

let sequencia = 0;
async function atualizar() {
  const minha = ++sequencia;
  const usuario = $('usuario').value.trim() || 'ana';
  const segmento = $('segmento').value;
  const plano = $('plano').value;
  $('painel').classList.toggle('panico', estado.panico);
  $('panico').classList.toggle('acionado', estado.panico);
  $('panico').setAttribute('aria-pressed', estado.panico);
  const ep = $('estado-panico');
  ep.textContent = estado.panico ? 'PÂNICO ACIONADO — TUDO CAIU' : 'CIRCUITO NORMAL';
  ep.classList.toggle('acionado', estado.panico);
  await Promise.all(estado.flags.map(async (f, i) => {
    const r = await fetch('/api/avaliar', {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ flag: f.nome, usuario, segmento, atributos: { plano },
        panico: estado.panico, ligada: f.ligada, kill: f.kill, rollout: f.rollout })
    });
    const a = await r.json();
    if (minha !== sequencia) return;
    const led = $('led-' + i);
    led.className = 'led ' + (a.ativa ? 'aceso' : 'apagado');
    $('motivo-' + i).innerHTML = (a.ativa ? '<b>ATIVA</b>' : '<b>desligada</b>') +
      ' · bucket ' + a.bucket + ' · ' + a.motivo + '<br>' + a.explicacao;
  }));
}

$('panico').addEventListener('click', () => { estado.panico = !estado.panico; atualizar(); });
['usuario', 'segmento', 'plano'].forEach(id => $(id).addEventListener('input', atualizar));
carregar();
</script>
</body>
</html>
"#;

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn rotas_basicas() {
        let (s, _, corpo) = responder("GET", "/api/health", "");
        assert_eq!(s, 200);
        assert!(corpo.contains("\"porta\":7260"));
        let (s, tipo, corpo) = responder("GET", "/", "");
        assert_eq!(s, 200);
        assert!(tipo.starts_with("text/html"));
        assert!(corpo.contains("PÂNICO"));
        let (s, _, corpo) = responder("GET", "/api/demo", "");
        assert_eq!(s, 200);
        assert!(corpo.contains("novo-checkout"));
        assert_eq!(responder("GET", "/nada", "").0, 404);
        assert_eq!(responder("DELETE", "/api/demo", "").0, 405);
    }

    #[test]
    fn avaliar_via_api_com_overrides() {
        let (s, _, corpo) = responder(
            "POST",
            "/api/avaliar",
            r#"{"flag":"novo-checkout","usuario":"ana","segmento":"beta","atributos":{"plano":"pro"}}"#,
        );
        assert_eq!(s, 200);
        assert!(corpo.contains("\"ativa\":true"), "{}", corpo);
        assert!(corpo.contains("segmento:beta"), "{}", corpo);
        // pânico derruba mesmo a ana do beta
        let (s, _, corpo) = responder(
            "POST",
            "/api/avaliar",
            r#"{"flag":"novo-checkout","usuario":"ana","segmento":"beta","panico":true}"#,
        );
        assert_eq!(s, 200);
        assert!(corpo.contains("panico-global"), "{}", corpo);
        // alavanca desligada via override
        let (_, _, corpo) = responder(
            "POST",
            "/api/avaliar",
            r#"{"flag":"modo-escuro","usuario":"ana","ligada":false}"#,
        );
        assert!(corpo.contains("flag-desligada"), "{}", corpo);
        assert_eq!(responder("POST", "/api/avaliar", r#"{"flag":"x","usuario":"a"}"#).0, 404);
        assert_eq!(responder("POST", "/api/avaliar", "não é json").0, 400);
        assert_eq!(
            responder("POST", "/api/avaliar", r#"{"flag":"modo-escuro","usuario":"a","rollout":101}"#).0,
            400
        );
    }
}
