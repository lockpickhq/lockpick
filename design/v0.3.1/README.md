# Lockpick 0.3.1: protótipo estático da home (estilo v3 "Claro")

Protótipo em HTML estático para aprovação **antes** de codar as telas do site, do desktop e
da CLI. Não é código de produto: nada aqui é importado pelo site, pelo app ou pela CLI.

Abra `design/v0.3.1/home.html` direto no navegador (sem servidor, sem rede). A barra no canto
inferior direito troca idioma e tema; a URL aceita `?lang=pt|en&theme=light|dark`. Sem
`theme`, segue o sistema, com claro como padrão.

Ordem da home (plano 0.3.1, seção 4): abertura com céu (título, "Instalar" e "Ver o app") →
janela grande do app (projetos | achados | detalhe com caminho do invasor e correção) → como o
invasor entra → chat "Pergunte ao Lockpick" (degrau 1a, local) → recursos → privacidade →
código aberto e preço → rodapé.

As cores, tipos, espaços e cantos vêm só de `packages/tokens/dist/v3.css`. As nuvens são
formas SVG nossas; nenhuma arte da referência foi copiada. Os números da janela e do terminal
(projetos, arquivos, tempo) são de exemplo.

## Capturas (`shots/`)

| Arquivo | O que é |
|---|---|
| `home-fold.<lang>.<theme>.png` | primeira dobra, 1440x900 |
| `home-full.<lang>.<theme>.png` | página inteira, 1440 px |
| `home-phone.<lang>.<theme>.png` | página inteira, celular 390 px |

Para regerar (o script falha se houver rede, erro de console, fonte não carregada ou rolagem
horizontal):

```sh
mkdir /tmp/pw && cd /tmp/pw && npm i playwright@1.57.0 && npx playwright install chromium
node <repo>/design/v0.3.1/scripts/shoot.mjs
```
