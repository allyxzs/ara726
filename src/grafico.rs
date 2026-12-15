//! Gráfico SVG determinístico gerado pelo próprio código: para cada flag
//! da demo, a barra é o percentual real de usuários sintéticos dentro na
//! simulação de 1000, e o traço é o rollout configurado. Quando os dois
//! não batem (kill-switch, flag desligada), é o painel contando a história.

use crate::exemplo::{config_demo, POPULACAO_DEMO};
use crate::nucleo::{fmt1, simular};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn grafico_svg() -> String {
    let cfg = config_demo();
    let largura = 820;
    let altura = 460;
    let x0 = 210.0f64;
    let x1 = 680.0f64;
    let mut svg = String::new();
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
        largura, altura, largura, altura
    ));
    svg.push_str("<rect width=\"820\" height=\"460\" fill=\"#2b2f33\"/>\n");
    svg.push_str("<rect x=\"18\" y=\"18\" width=\"784\" height=\"424\" rx=\"14\" fill=\"#3a4046\" stroke=\"#171a1d\" stroke-width=\"3\"/>\n");
    for (cx, cy) in [(42, 42), (778, 42), (42, 418), (778, 418)] {
        svg.push_str(&format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"9\" fill=\"#22262a\" stroke=\"#8b949e\" stroke-width=\"2\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#8b949e\" stroke-width=\"2\"/>\n",
            cx, cy, cx - 6, cy, cx + 6, cy
        ));
    }
    svg.push_str("<text x=\"60\" y=\"66\" font-family=\"monospace\" font-size=\"21\" font-weight=\"bold\" fill=\"#f2c14e\">ARA 726 · FEATURE FLAGS</text>\n");
    svg.push_str(&format!(
        "<text x=\"60\" y=\"90\" font-family=\"monospace\" font-size=\"13\" fill=\"#c9d1d9\">simulação local de {} usuários sintéticos por flag — barra: % dentro · traço amarelo: rollout configurado</text>\n",
        POPULACAO_DEMO
    ));
    // grade 0/25/50/75/100
    for pct in [0, 25, 50, 75, 100] {
        let x = x0 + (x1 - x0) * pct as f64 / 100.0;
        svg.push_str(&format!(
            "<line x1=\"{:.1}\" y1=\"112\" x2=\"{:.1}\" y2=\"392\" stroke=\"#4b535c\" stroke-width=\"1\"/><text x=\"{:.1}\" y=\"410\" font-family=\"monospace\" font-size=\"11\" fill=\"#8b949e\" text-anchor=\"middle\">{}%</text>\n",
            x, x, x, pct
        ));
    }
    for (i, flag) in cfg.flags.iter().enumerate() {
        let sim = simular(&cfg, &flag.nome, POPULACAO_DEMO).expect("flag da demo");
        let y = 122.0 + i as f64 * 46.0;
        let pct = sim.percentual();
        let w = (x1 - x0) * pct / 100.0;
        let cor = if flag.kill {
            "#e5534b"
        } else if !flag.ligada {
            "#6e7681"
        } else {
            "#3fb950"
        };
        svg.push_str(&format!(
            "<text x=\"196\" y=\"{:.0}\" font-family=\"monospace\" font-size=\"13\" fill=\"#e6edf3\" text-anchor=\"end\">{}</text>\n",
            y + 17.0,
            esc(&flag.nome)
        ));
        svg.push_str(&format!(
            "<rect x=\"{:.1}\" y=\"{:.0}\" width=\"{:.1}\" height=\"24\" rx=\"4\" fill=\"#22262a\"/>\n",
            x0, y, x1 - x0
        ));
        if w > 0.0 {
            svg.push_str(&format!(
                "<rect x=\"{:.1}\" y=\"{:.0}\" width=\"{:.1}\" height=\"24\" rx=\"4\" fill=\"{}\"/>\n",
                x0, y, w, cor
            ));
        }
        let xr = x0 + (x1 - x0) * flag.rollout as f64 / 100.0;
        svg.push_str(&format!(
            "<line x1=\"{:.1}\" y1=\"{:.0}\" x2=\"{:.1}\" y2=\"{:.0}\" stroke=\"#f2c14e\" stroke-width=\"3\"/>\n",
            xr, y - 4.0, xr, y + 28.0
        ));
        svg.push_str(&format!(
            "<text x=\"688\" y=\"{:.0}\" font-family=\"monospace\" font-size=\"11\" fill=\"#e6edf3\">{}% ({}/{})</text>\n",
            y + 17.0,
            fmt1(pct),
            sim.ativas,
            sim.populacao
        ));
    }
    svg.push_str("</svg>\n");
    svg
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn grafico_deterministico_e_completo() {
        let a = grafico_svg();
        assert_eq!(a, grafico_svg());
        for nome in ["novo-checkout", "busca-ia", "modo-escuro", "pagamento-pix", "relatorio-legado", "experimento-preco"] {
            assert!(a.contains(nome), "faltou {}", nome);
        }
        assert!(a.starts_with("<svg"));
    }
}
