# Comparação lado a lado (rodada 2)

Capturas feitas com Playwright (Chromium headless) em 2026-11-25, nas versões em português que o dono indicou. A rodada 2 atende ao pedido "detalhar mais e deixar mais organizado" e às logos novas.

| Arquivo | O que mostra |
|---|---|
| [`comparacao-pagina-inteira.png`](comparacao-pagina-inteira.png) | **página inteira em 1440, lado a lado**: opencode.ai/br · cursor.com/pt-BR · openbot.run/pt · Lockpick /pt/ (organização e respiro) |
| [`comparacao-1440-escuro.png`](comparacao-1440-escuro.png) | primeira dobra em 1440, modo escuro |
| [`comparacao-1440-claro.png`](comparacao-1440-claro.png) | primeira dobra em 1440, modo claro |
| [`comparacao-390.png`](comparacao-390.png) | primeira dobra no celular (390) |
| `lockpick/` | site do Lockpick com a logo oficial Keyway (EN, PT e a página de marca `/logos.html`; 1440 e 390; escuro e claro). Dobra em PNG, página inteira em JPG |
| `referencias/` | capturas das referências e `medidas.json` (fontes, cores, raios, gradientes e alinhamento medidos) |

`openbot.run/pta` (o link enviado) responde 404 (`referencias/openbot-pta-404-1440.png`). Por isso foi usado `openbot.run/pt`.

## O que mudou na organização

O site agora conta uma história em sequência, uma seção por objetivo, todas com o mesmo cabeçalho (número · rótulo em mono, título curto, uma frase) e o mesmo espaçamento (128 px entre seções no desktop, 72 no celular):

0. **O que é**: título, uma frase, instalação em abas e uma prévia real do terminal. Embaixo, "Comece em três passos" (instale, varra, corrija).
1. **O problema, com prova**: quatro casos reais (código do app de exemplo ao lado do laudo real).
2. **Como funciona**: os quatro passos (acha, prova, corrige, reconfere) são abas, e cada um mostra a saída exata que gera.
3. **O que ele encontra**: as 24 regras agrupadas em 7 categorias. Cada regra abre com "o que ela pega", "como corrigir" e, quando existe, o antes/depois real do `lockpick fix`.
4. **Demo**: a execução completa (scan, fix --dry-run, exemplo seguro).
5. **Para quem**: devs, quem não programa e agências. O que ainda não existe aparece marcado como "Em breve".
6. **Open source e privacidade.**
7. **Para agentes e CI.**
8. **Preços.**
9. **Dúvidas.**

A navegação tem âncoras para cada seção e marca a seção visível. No celular, ela vira uma faixa rolável embaixo do logo.

Na comparação de página inteira, o Lockpick fica mais perto do OpenCode no ritmo (blocos alinhados à esquerda, linhas finas, nada empilhado) e do Cursor na hierarquia (um título curto por seção, o produto real em cada bloco). Não usamos os cartões coloridos nem o brilho do OpenBot, que não combinam com uma ferramenta de segurança.

## Lighthouse (build estático, `astro preview`, Chromium 159; celular com 3 execuções)

| Página | Perfil | Desempenho | Acessibilidade | Boas práticas | SEO | LCP | TBT | CLS |
|---|---|---|---|---|---|---|---|---|
| / | celular | 97–98 | 100 | 100 | 100 | 0,8 s | 180–200 ms | 0 |
| / | desktop | 100 | 100 | 100 | 100 | 0,3 s | 0 ms | 0 |
| /pt/ | celular | 97–98 | 100 | 100 | 100 | 0,8–1,2 s | 150–190 ms | 0–0,007 |
| /pt/ | desktop | 100 | 100 | 100 | 100 | 0,3 s | 0 ms | 0 |
| /logos.html (marca) | celular / desktop | 100 | 100 | 100 | 100 | | | 0 |
