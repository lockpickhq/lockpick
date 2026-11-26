# Comparação lado a lado

Capturas feitas com Playwright (Chromium headless) em 2026-11-25, nas versões em português que o dono indicou.

| Arquivo | O que mostra |
|---|---|
| [`comparacao-1440-escuro.png`](comparacao-1440-escuro.png) | primeira dobra em 1440 px, modo escuro: opencode.ai/br · cursor.com/pt-BR · openbot.run/pt · Lockpick /pt/ |
| [`comparacao-1440-claro.png`](comparacao-1440-claro.png) | o mesmo no modo claro |
| [`comparacao-390.png`](comparacao-390.png) | primeira dobra no celular (390 px) |
| `referencias/` | capturas das referências (dobra em PNG, página inteira em JPG) e `medidas.json` com fontes, cores, raios, gradientes e alinhamento medidos |
| `lockpick/` | capturas do site do Lockpick (EN, PT e logos; 1440 e 390; escuro e claro) |

`openbot.run/pta` (o link enviado) responde 404 (`referencias/openbot-pta-404-1440.png`). Por isso foi usado `openbot.run/pt`.

## Leitura da comparação

- **Mesma linguagem do OpenCode:** título descritivo em mono, alinhado à esquerda, cantos retos, zero gradiente, rótulos de seção à esquerda e conteúdo técnico de verdade. Não copiamos a navegação `[1]` nem os cartões de produto, que são assinatura deles.
- **Produto real ocupando a tela, como no Cursor e no OpenBot:** o terminal com a saída verdadeira do `lockpick 0.1.0` aparece na primeira dobra em 1440 px e ocupa a largura toda. No celular ele começa logo abaixo da instalação.
- **A marca vira glifo, como a do OpenBot:** o ⟟ é um caractere de verdade e aparece igual no favicon, no cabeçalho e na própria saída da CLI.
- **O que não fizemos de propósito:** brilho roxo e cartões pastel (OpenBot), depoimentos e logos de clientes (Cursor) e contagem de estrelas (OpenCode). O Lockpick ainda não lançou, e qualquer número ou depoimento seria inventado.
- **Ponto em que as referências ainda estão à frente:** o Cursor e o OpenBot têm demos *interativas* do app. A nossa é uma reprodução da saída gravada (com abas e "Repetir"). Quando o app desktop existir, ele entra no lugar.

## Lighthouse (build estático, `astro preview`, Chromium 159)

| Página | Perfil | Desempenho | Acessibilidade | Boas práticas | SEO | LCP | TBT | CLS |
|---|---|---|---|---|---|---|---|---|
| / | celular | 98–99 (3 execuções; uma execução fria deu 80) | 100 | 100 | 100 | 0,9–1,0 s | 90–170 ms | 0 |
| / | desktop | 100 | 100 | 100 | 100 | 0,3 s | 0 ms | 0 |
| /pt/ | celular | 98 | 100 | 100 | 100 | 0,9 s | 160 ms | 0 |
| /pt/ | desktop | 100 | 100 | 100 | 100 | 0,3 s | 0 ms | 0 |

`/logos.html` tem SEO 66 de propósito: a página é `noindex` (é página interna de marca).
