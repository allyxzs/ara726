# ARA 726 · Feature Flags

![Demonstração do painel de disjuntores: os disjuntores assentam um a um e a alavanca vermelha de pânico derruba tudo](assets/demo.gif)

<p align="center">
  <img src="assets/logo.svg" width="96" alt="Logo do ARA 726: painel com dois disjuntores e a alavanca vermelha de emergência">
</p>

**Cada lançamento no seu disjuntor.**

O ARA 726 é um painel de feature flags 100% local, em português: você
libera uma funcionalidade aos poucos (rollout percentual), libera de
imediato para um segmento ou atributo, desliga um disjuntor específico
com o kill-switch — e, se algo pegar fogo, puxa a alavanca vermelha de
pânico e derruba **todas** as flags de uma vez. Toda avaliação vem
explicada, com o motivo. Nada sai da sua máquina: sem nuvem, sem conta,
sem telemetria, sem crates externas — só a stdlib do Rust.

![Print do painel de disjuntores com as seis flags da demonstração e a alavanca de emergência](assets/print.png)

## Como a decisão é tomada

Para cada par flag+usuário, o painel calcula um **bucket de 0 a 99** com
o hash FNV-1a de `flag:usuário`. O mesmo par cai sempre no mesmo bucket —
então subir o rollout de 10% para 25% só **adiciona** usuários, nunca
tira quem já entrou. A ordem de decisão é esta, e a primeira regra que
bate vence (o motivo sai junto na resposta):

1. **Pânico global** acionado → desligada (`panico-global`)
2. **Kill-switch** da flag → desligada (`kill-switch`)
3. Disjuntor da flag **desligado** → desligada (`flag-desligada`)
4. **Segmento** do usuário na lista de liberação → ativa (`segmento:beta`)
5. **Atributo** casa com uma regra → ativa (`atributo:plano=pro`)
6. **Bucket < rollout** → ativa (`rollout`); senão, `fora-do-rollout`

## A demonstração, com valores conferidos

`./bin/ara726 demo` roda um painel fixo de 6 flags e 4 usuários
(determinístico e offline — os números abaixo são os da demo):

| flag | estado | rollout | simulação de 1000 usuários sintéticos |
|---|---|---|---|
| `novo-checkout` | ligada | 25% | dentro 247/1000 (24,7%) |
| `busca-ia` | ligada | 50% | dentro 515/1000 (51,5%) |
| `modo-escuro` | ligada | 100% | dentro 1000/1000 (100,0%) |
| `pagamento-pix` | ligada | 10% | dentro 104/1000 (10,4%) |
| `relatorio-legado` | desligada | 100% | dentro 0/1000 (0,0%) |
| `experimento-preco` | kill-switch | 80% | dentro 0/1000 (0,0%) |

Repare nas duas últimas linhas: rollout alto não salva flag desligada
nem flag derrubada pelo kill-switch. E nas avaliações individuais:

- **ana** (segmento `beta`, plano `pro`): `novo-checkout` **ATIVA** com
  bucket 32 — acima dos 25% do rollout, mas o segmento beta libera na
  hora (motivo `segmento:beta`).
- **carla** (segmento `publico`, plano `pro`): `novo-checkout` **ATIVA**
  com bucket 99, pela regra de atributo (motivo `atributo:plano=pro`).
- **bruno** (segmento `publico`, plano `free`): `novo-checkout`
  desligada, bucket 62 ≥ 25% (motivo `fora-do-rollout`).
- **diego** (segmento `interno`): `busca-ia` ATIVA pelo segmento e
  `pagamento-pix` ATIVA pelo rollout (bucket 9 < 10%).
- Com o **pânico** acionado, até a ana perde o `novo-checkout`
  (motivo `panico-global`).

![Gráfico da simulação: percentual dentro por flag contra o rollout configurado](assets/grafico.svg)

O gráfico acima é gerado pelo próprio código (`./bin/ara726 grafico`):
a barra é o percentual real de usuários sintéticos dentro na simulação
de 1000, e o traço amarelo é o rollout configurado.

## Como rodar (CLI)

Requer apenas Rust/cargo (nenhuma crate é baixada).

```sh
./bin/ara726 demo                 # painel de demonstração fixo
./bin/ara726 flags                # lista as flags da configuração
./bin/ara726 avaliar --flag novo-checkout --usuario ana --segmento beta --atributo plano=pro
./bin/ara726 avaliar --flag pagamento-pix --usuario bruno --segmento publico
./bin/ara726 avaliar --flag modo-escuro --usuario ana --panico
./bin/ara726 simular --populacao 1000
./bin/ara726 grafico              # regrava assets/grafico.svg
./bin/ara726 serve                # painel web em http://127.0.0.1:7260/
./bin/ara726 --version
./bin/ara726 --help
```

Saídas reais dos exemplos:

```text
$ ./bin/ara726 avaliar --flag novo-checkout --usuario ana --segmento beta --atributo plano=pro
novo-checkout para ana: ATIVA (bucket 32, rollout 25%, motivo segmento:beta)
  segmento 'beta' está na lista de liberação imediata

$ ./bin/ara726 avaliar --flag pagamento-pix --usuario bruno --segmento publico
pagamento-pix para bruno: desligada (bucket 25, rollout 10%, motivo fora-do-rollout)
  bucket 25 ≥ rollout 10%: ainda fora do lançamento gradual

$ ./bin/ara726 simular --populacao 1000 --flag novo-checkout
Simulação local de 1000 usuários sintéticos (usuario-0001…usuario-1000, sem segmento/atributos):
  novo-checkout      rollout  25%  dentro 247/1000 (24,7%)  faixas de bucket [100 98 98 105 105 99 103 102 94 96]
```

A simulação é **local e rotulada como tal**: os usuários são sintéticos
e determinísticos (`usuario-0001`…`usuario-N`, sem segmento/atributos),
gerados só para conferir a distribuição dos buckets. Nenhum dado real
de usuário é usado em demo, testes ou CI.

## Suas próprias flags (`exemplo/flags.json`)

O formato é JSON simples, lido por um parser próprio mínimo (sem
crates). Aponte qualquer comando para o seu arquivo com `--arquivo`:

```json
{
  "panico_global": false,
  "flags": [
    {
      "nome": "novo-checkout",
      "descricao": "Checkout redesenhado, liberando aos poucos",
      "ligada": true,
      "rollout": 25,
      "kill": false,
      "segmentos": ["beta"],
      "atributos": { "plano": "pro" }
    }
  ]
}
```

```sh
./bin/ara726 flags --arquivo exemplo/flags.json
./bin/ara726 avaliar --flag busca-ia --usuario diego --segmento interno --arquivo exemplo/flags.json
./bin/ara726 simular --populacao 5000 --arquivo exemplo/flags.json
```

Campos omitidos assumem o padrão seguro: `ligada: true`, `rollout: 0`
(ninguém entra até você subir), `kill: false`, sem regras. Rollout fora
de 0–100, nome duplicado ou JSON quebrado são recusados com mensagem
clara.

## Interface web — o painel de disjuntores

`./bin/ara726 serve` abre o painel em **http://127.0.0.1:7260/** (só
localhost). Cada flag é um disjuntor físico: alavanca que sobe e desce,
LED verde/vermelho com o resultado para o usuário escolhido, slider de
rollout, botão de kill-switch e o motivo da avaliação embaixo. À
direita, a caixa listrada de emergência guarda a **alavanca vermelha de
pânico**: puxe e o painel inteiro acende em vermelho com todas as flags
caídas; empurre de volta e o circuito normaliza. Troque o usuário, o
segmento ou o plano e veja os LEDs responderem — o mesmo nome cai
sempre no mesmo bucket. Cada interação chama a API local de verdade.

## API JSON local

| rota | o que faz |
|---|---|
| `GET /` | o painel de disjuntores (HTML/CSS/JS inline, sem CDN) |
| `GET /api/health` | `{"status":"ok","agente":"ara726","porta":7260}` |
| `GET /api/demo` | flags, avaliações dos 4 usuários da demo e simulações |
| `POST /api/avaliar` | avalia uma flag para um usuário, com motivo |

```sh
curl -s http://127.0.0.1:7260/api/health
curl -s -X POST http://127.0.0.1:7260/api/avaliar \
  -H 'Content-Type: application/json' \
  -d '{"flag":"novo-checkout","usuario":"ana","segmento":"beta","atributos":{"plano":"pro"}}'
# {"flag":"novo-checkout","usuario":"ana","bucket":32,"rollout":25,"ativa":true,
#  "motivo":"segmento:beta","explicacao":"segmento 'beta' está na lista de liberação imediata"}
```

O corpo de `POST /api/avaliar` aceita ainda os campos opcionais
`panico`, `ligada`, `kill` e `rollout`, que sobrescrevem o estado do
painel naquela avaliação — é assim que as alavancas da interface
conversam com a API.

## Testes

```sh
cargo test        # ou: make test
make check        # testes + gráfico regerado e conferido byte a byte
```

São 18 testes: núcleo (bucket determinístico, rollout que só adiciona,
ordem de decisão completa, simulação, validação do JSON), parser JSON,
gráfico determinístico, rotas da API e integração de ponta a ponta
(CLI `demo`/`avaliar`/`simular`/`--version` e servidor em socket de
verdade respondendo `/api/health` e `POST /api/avaliar`).

## Privacidade

Tudo roda na sua máquina: o servidor escuta apenas em `127.0.0.1`, não
há rede externa, contas, telemetria nem dependências — o binário é Rust
só com stdlib. As flags, os usuários da demo e a população simulada são
dados locais de exemplo; nenhum segredo é lido, guardado ou enviado.

## Licença

MIT © 2026 allyxzs — veja [LICENSE](LICENSE).
