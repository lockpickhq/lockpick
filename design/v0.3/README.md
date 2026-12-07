# Lockpick v0.3: sistema visual v2 e protótipos (DZ1)

Protótipos navegáveis em HTML estático para o dono aprovar **antes** de qualquer código de
tela (DK1, CL1, CL3, CL4, SW1). Não são código de produto: nada aqui é importado pelo
site, pelo desktop ou pela CLI.

Abra `design/v0.3/index.html` direto no navegador (sem servidor). A barra no canto inferior
direito troca idioma (pt/en) e tema (escuro/claro); a URL aceita `?lang=en&theme=light`.

## O que tem

| Tela | Arquivo | Captura (`shots/`) |
|---|---|---|
| Sistema visual v2 | `system.html` | `system-tokens.*.png` |
| Desktop: o que há de novo | `desktop/whats-new.html` | `desktop-1-whats-new.*.png` |
| Desktop: início (pasta ou GitHub) | `desktop/home.html` | `desktop-2-home.*.png` |
| Desktop: conectar GitHub (device flow) | `desktop/github-connect.html` | `desktop-3-github-connect.*.png` |
| Desktop: lista de repositórios | `desktop/github.html` | `desktop-4-github-repos.*.png` |
| Desktop: painel do projeto (3 coisas para fazer agora) | `desktop/project.html` | `desktop-5-project.*.png` |
| Desktop: caminho do invasor | `desktop/attack-path.html` | `desktop-6-attack-path.*.png` |
| Desktop: corrigir tudo, revisão por arquivo | `desktop/fix-all.html` | `desktop-7-fix-all.*.png` |
| CLI: `lockpick` (tela inicial) | `cli/home.html` | `cli-1-home.*.png` |
| CLI: `lockpick scan` | `cli/scan.html` | `cli-2-scan.*.png` |
| Landing (1440 px e celular 390 px) | `site/landing.html` | `site-1-landing.*.png`, `site-2-landing-phone.*.png` |

Cada captura existe em 4 versões: `pt.dark`, `pt.light`, `en.dark`, `en.light`.

## Os tokens

A fonte é `packages/tokens/tokens-v2.json`, ao lado do `tokens.json` (v1), que **não mudou**:
o site e o desktop continuam iguais até cada tela migrar. O build gera:

- `dist/v2.css`: variáveis CSS, temas escuro e claro, movimento reduzido; inclui `--ansi-*`
  do tema do terminal;
- `dist/v2.js` e `dist/v2.d.ts`: os mesmos valores para scripts;
- `dist/ansi.json`: a paleta da CLI (índice xterm-256 para terminal escuro e claro, cor
  básica de 16 e símbolos UTF-8/ASCII por gravidade), para o CL4 ler no build do Rust.

`npm test` em `packages/tokens` confere: AA (4,5:1) de todo texto em todas as superfícies
nos dois temas, também sobre os fundos tingidos; texto sobre a cor de marca; a cor de marca
diferente de toda gravidade; exatamente 3 tamanhos de tipo principais + o rótulo; cantos retos
mais o entalhe; ritmo de 4 px na grade; que cada índice xterm-256 renderiza a cor testada e
passa AA no terminal escuro e no claro; símbolos de gravidade distintos em UTF-8 e ASCII.

## Decisões de identidade

- **Grafite e papel**, levemente quentes, em vez do preto e branco puros de template.
- **Uma cor de marca, ultramar (`--key`)**, só para a próxima ação: botão principal, foco,
  item ativo, o "depois" de uma nota. Nunca significa bom nem ruim, e a nota usa a faixa de
  gravidade, não a marca.
- **Mono é a voz** (títulos, números, rótulos, tudo que a CLI também imprime); sans só para
  parágrafos. Três tamanhos: 13, 20 e 40 px (a landing escala o display de 40 a 72).
- **O corte do símbolo** (o degrau da fechadura) aparece em três lugares e só neles: o entalhe
  de 6 px do botão principal, o ícone de "caminho" e os conectores do caminho do invasor, e a
  escada "acha → prova → corrige → vigia → certifica" da landing.
- **Gravidade = forma + cor + palavra** (■ crítico, ◆ alto, ▲ médio, ● baixo, ○ info), igual
  no desktop, na CLI e com `NO_COLOR`.
- **Ícones desenhados** na grade de 16 do desktop atual (`apps/desktop/src/components/icons`),
  mais 13 novos no mesmo traço. Nenhum ícone de banco, nenhum gradiente, nenhum desfoque.
- **Nada inventado:** os números da landing vêm de `bench/baseline.json` (benchmark sintético
  público, dito com essas palavras); o "teste no site no ar" e o selo aparecem como "em breve".

Comparação com OpenCode, Cursor, Linear e Raycast: última seção de `system.html`.

## Refazer as capturas

O Playwright não é dependência do repositório. Rode de qualquer pasta que o tenha:

```sh
mkdir /tmp/pw && cd /tmp/pw && npm i playwright@1.57.0 && npx playwright install chromium
node <repo>/design/v0.3/scripts/shoot.mjs           # todas (48 PNGs)
node <repo>/design/v0.3/scripts/shoot.mjs project   # só as que têm "project" no nome
```

`LP_CHROME=<caminho do chrome.exe>` usa um Chromium já instalado. As telas do desktop são
capturadas antes da landing, que mostra a captura do painel.

## Fontes

Geist e Geist Mono (SIL OFL 1.1, `assets/fonts/OFL.txt`), só o subconjunto latino, as mesmas
que o site e o desktop já usam via `@fontsource-variable`.
