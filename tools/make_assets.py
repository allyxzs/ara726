#!/usr/bin/env python3
"""Gera assets/print.png e assets/demo.gif (820x460) desenhando o painel
de disjuntores do ARA 726 com os valores reais da demo (lidos da saída
do binário): os disjuntores assentam um a um com o LED da avaliação da
ana, e nos últimos quadros a alavanca vermelha de pânico desce e derruba
o painel inteiro."""
import pathlib
import re
import subprocess

from PIL import Image, ImageDraw, ImageFont

RAIZ = pathlib.Path(__file__).resolve().parent.parent
W, H = 820, 460

FUNDO = (23, 25, 28)
PAINEL = (51, 56, 63)
PAINEL_CLARO = (69, 76, 84)
BORDA = (16, 18, 20)
CAIXA = (25, 28, 31)
CAIXA_CLARA = (34, 38, 42)
TEXTO = (230, 237, 243)
CINZA = (154, 167, 180)
AMARELO = (242, 193, 78)
VERDE = (63, 185, 80)
VERMELHO = (229, 83, 75)
VERMELHO_ESCURO = (92, 23, 18)
MANETE = (75, 83, 92)
MANETE_CLARA = (125, 135, 145)


def fonte(tamanho, negrito=False):
    nome = "DejaVuSansMono-Bold.ttf" if negrito else "DejaVuSansMono.ttf"
    caminho = f"/usr/share/fonts/truetype/dejavu/{nome}"
    if pathlib.Path(caminho).exists():
        return ImageFont.truetype(caminho, tamanho)
    return ImageFont.load_default()


def valores_demo():
    saida = subprocess.run(
        [str(RAIZ / "bin" / "ara726"), "demo"],
        capture_output=True, text=True, check=True,
    ).stdout
    # estado de cada flag no painel
    flags = []
    for nome, estado, rollout in re.findall(
        r"^  (\S+)\s+(ligada|desligada|KILL-SWITCH)\s+rollout\s+(\d+)%", saida, re.M
    ):
        flags.append({"nome": nome, "estado": estado, "rollout": int(rollout)})
    # avaliações da ana (primeiro bloco)
    bloco_ana = saida.split("ana (segmento beta, plano pro):")[1].split("bruno")[0]
    for f in flags:
        m = re.search(
            rf"{re.escape(f['nome'])}\s+(ATIVA|desligada)\s+bucket\s+(\d+)\s+motivo (\S+)",
            bloco_ana,
        )
        f["ativa_ana"] = m.group(1) == "ATIVA"
        f["bucket_ana"] = int(m.group(2))
        f["motivo_ana"] = m.group(3)
    # simulação de 1000
    for f in flags:
        m = re.search(
            rf"{re.escape(f['nome'])}\s+rollout\s+\d+%\s+dentro (\d+)/1000 \(([\d,]+)%\)",
            saida,
        )
        f["sim_ativas"] = int(m.group(1))
        f["sim_pct"] = m.group(2)
    return flags


def parafuso(d, cx, cy):
    d.ellipse([cx - 9, cy - 9, cx + 9, cy + 9], fill=(86, 94, 102), outline=BORDA, width=2)
    d.line([cx - 6, cy + 4, cx + 6, cy - 4], fill=(34, 38, 42), width=3)


def disjuntor(d, x, y, w, h, f, assentado, panico, pulso=0):
    d.rounded_rectangle([x, y, x + w, y + h], 10, fill=CAIXA, outline=BORDA, width=2)
    d.line([x + 8, y + 2, x + w - 8, y + 2], fill=(60, 67, 75), width=2)
    # trilho e manete
    sx, sy, sw, sh = x + 12, y + 12, 34, h - 24
    d.rounded_rectangle([sx, sy, sx + sw, sy + sh], 7, fill=(16, 18, 20), outline=BORDA, width=2)
    d.rounded_rectangle([sx + 13, sy + 7, sx + 21, sy + sh - 7], 4, fill=(6, 7, 8))
    ligada = f["estado"] != "desligada"
    if not assentado:
        topo = sy + sh // 2 - 14
    elif ligada:
        topo = sy + 6
    else:
        topo = sy + sh - 34
    cor_manete = VERMELHO if f["estado"] == "KILL-SWITCH" else MANETE
    d.rounded_rectangle([sx + 4, topo, sx + sw - 4, topo + 28], 6, fill=cor_manete, outline=BORDA, width=2)
    d.line([sx + 8, topo + 3, sx + sw - 8, topo + 3], fill=MANETE_CLARA, width=2)
    faixa = VERDE if ligada and f["estado"] != "KILL-SWITCH" else VERMELHO
    d.rounded_rectangle([sx + 10, topo + 12, sx + sw - 10, topo + 17], 2, fill=faixa)
    # etiqueta, LED e dados
    tx = x + 58
    ativa = f["ativa_ana"] and assentado and not panico
    led = VERDE if ativa else (VERMELHO if assentado else (58, 63, 69))
    if pulso and assentado:
        d.ellipse([tx - 3, y + 10, tx + 15, y + 28], outline=led, width=2)
    d.ellipse([tx, y + 13, tx + 12, y + 25], fill=led, outline=BORDA, width=1)
    d.text((tx + 18, y + 11), f["nome"], font=fonte(14, True), fill=TEXTO)
    # barra de rollout
    bx, by, bw = tx, y + 38, w - 74
    d.rounded_rectangle([bx, by, bx + bw, by + 11], 4, fill=(16, 18, 20))
    if f["rollout"] > 0:
        cor = VERMELHO if f["estado"] == "KILL-SWITCH" else (CINZA if not ligada else VERDE)
        d.rounded_rectangle([bx, by, bx + bw * f["rollout"] // 100, by + 11], 4, fill=cor)
    d.text((bx, by + 15), f"rollout {f['rollout']}% · sim {f['sim_ativas']}/1000",
           font=fonte(11), fill=CINZA)
    if panico:
        motivo = "panico-global"
    elif assentado:
        motivo = f["motivo_ana"]
    else:
        motivo = "…"
    d.text((bx, by + 31), f"ana b{f['bucket_ana']} · {motivo}", font=fonte(11),
           fill=AMARELO if assentado else CINZA)


def cena(flags, assentados, panico, descida_panico, pulso=0):
    """descida_panico: 0 = alavanca em cima, 1 = totalmente embaixo."""
    img = Image.new("RGB", (W, H), FUNDO)
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([16, 14, W - 16, H - 14], 18, fill=PAINEL,
                        outline=VERMELHO if panico else BORDA, width=5 if panico else 3)
    d.line([30, 17, W - 30, 17], fill=PAINEL_CLARO, width=2)
    for cx, cy in [(38, 36), (W - 38, 36), (38, H - 36), (W - 38, H - 36)]:
        parafuso(d, cx, cy)
    # placa amarela
    d.rounded_rectangle([150, 28, W - 150, 76], 6, fill=AMARELO, outline=(138, 106, 20), width=2)
    titulo = "ARA 726 · FEATURE FLAGS"
    f_t = fonte(20, True)
    tw = d.textlength(titulo, font=f_t)
    d.text(((W - tw) / 2, 34), titulo, font=f_t, fill=(42, 32, 7))
    sub = "painel de disjuntores — lançamento gradual sem sair da máquina"
    f_s = fonte(11)
    tw = d.textlength(sub, font=f_s)
    d.text(((W - tw) / 2, 58), sub, font=f_s, fill=(90, 70, 14))
    # grade de disjuntores 2x3
    gx, gy, gw, gh, gap = 38, 92, 252, 100, 10
    for i, f in enumerate(flags):
        x = gx + (i % 2) * (gw + gap)
        y = gy + (i // 2) * (gh + gap)
        disjuntor(d, x, y, gw, gh, f, i < assentados, panico, pulso)
    # coluna do pânico
    px, py, pw, ph = 566, 92, 216, 320
    # listras de advertência recortadas pela máscara da caixa
    listras = Image.new("RGB", (pw, ph), (43, 47, 51))
    dl = ImageDraw.Draw(listras)
    for faixa in range(0, pw + ph, 28):
        dl.line([faixa, 0, faixa - ph, ph], fill=(58, 44, 7), width=13)
    mascara = Image.new("L", (pw, ph), 0)
    ImageDraw.Draw(mascara).rounded_rectangle([0, 0, pw - 1, ph - 1], 10, fill=255)
    img.paste(listras, (px, py), mascara)
    d.rounded_rectangle([px, py, px + pw, py + ph], 10, outline=BORDA, width=2)
    d.rounded_rectangle([px + 12, py + 12, px + pw - 12, py + ph - 12], 8, fill=(29, 33, 38), outline=BORDA, width=2)
    d.text((px + 52, py + 24), "EMERGÊNCIA", font=fonte(15, True), fill=(255, 157, 151))
    d.text((px + 34, py + 48), "puxe: tudo cai na hora", font=fonte(11), fill=CINZA)
    # trilho e manete vermelha
    sx, sy, sw, sh = px + 58, py + 76, 100, 176
    d.rounded_rectangle([sx, sy, sx + sw, sy + sh], 14, fill=(43, 15, 13), outline=VERMELHO_ESCURO, width=3)
    d.rounded_rectangle([sx + 43, sy + 12, sx + 57, sy + sh - 12], 7, fill=(6, 7, 8))
    topo = sy + 12 + int((sh - 76) * descida_panico)
    d.rounded_rectangle([sx + 12, topo, sx + sw - 12, topo + 52], 10, fill=(201, 58, 50),
                        outline=VERMELHO_ESCURO, width=2)
    d.line([sx + 18, topo + 5, sx + sw - 18, topo + 5], fill=(255, 180, 174), width=3)
    rotulo = "PÂNICO"
    f_p = fonte(17, True)
    tw = d.textlength(rotulo, font=f_p)
    d.text((sx + (sw - tw) / 2, topo + 16), rotulo, font=f_p, fill=(255, 255, 255))
    estado = "PÂNICO ACIONADO" if panico else "CIRCUITO NORMAL"
    f_e = fonte(13, True)
    tw = d.textlength(estado, font=f_e)
    d.text((px + (pw - tw) / 2, py + ph - 44), estado, font=f_e,
           fill=VERMELHO if panico else VERDE)
    return img


def main():
    flags = valores_demo()
    assert len(flags) == 6, flags
    quadros = []
    # 0–5: disjuntores assentam um a um; 6–7: painel normal; 8: alavanca
    # a meio caminho; 9–11: pânico acionado, tudo vermelho.
    for i in range(6):
        quadros.append(cena(flags, assentados=i + 1, panico=False, descida_panico=0.0, pulso=i % 2))
    quadros.append(cena(flags, assentados=6, panico=False, descida_panico=0.0, pulso=0))
    quadros.append(cena(flags, assentados=6, panico=False, descida_panico=0.0, pulso=1))
    quadros.append(cena(flags, assentados=6, panico=False, descida_panico=0.55, pulso=0))
    for k in range(3):
        quadros.append(cena(flags, assentados=6, panico=True, descida_panico=1.0, pulso=k % 2))
    quadros[6].save(RAIZ / "assets" / "print.png")
    quadros[0].save(
        RAIZ / "assets" / "demo.gif",
        save_all=True,
        append_images=quadros[1:],
        duration=420,
        loop=0,
    )
    print(f"print.png e demo.gif gerados ({len(quadros)} quadros, {W}x{H})")


if __name__ == "__main__":
    main()
