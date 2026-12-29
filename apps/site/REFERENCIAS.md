# Referências — o que torna OpenCode, Cursor e OpenBot autênticos

Estudo feito ao vivo em 2026-11-25 com Playwright (Chromium headless, locale pt-BR), em desktop 1440×900 e celular 390×844, nos modos escuro e claro, nos links exatos que o dono mandou:
**https://opencode.ai/br**, **https://cursor.com/pt-BR** e **https://openbot.run/pt**.
Capturas e medidas: [`capturas-comparacao/referencias/`](capturas-comparacao/referencias/) (`*-fold.png` = primeira dobra, `*-full.png` = página inteira, `medidas.json` = estilos medidos).

> O link enviado, `https://openbot.run/pta`, responde **404** (captura em `openbot-pta-404-1440.png`). A versão em português é `https://openbot.run/pt` (200), e é essa que foi estudada. Um estudo anterior com openclaw.ai foi descartado a pedido do dono.

## Medidas (desktop 1440, modo escuro)

| | OpenCode /br | Cursor /pt-BR | OpenBot /pt |
|---|---|---|---|
| Fundo | quase preto neutro (`#0c0c0c`–`#161616`) | `rgb(20,18,11)`, quente | `rgb(26,26,26)`, grafite neutro |
| Título | **mono própria** (OpenTUI Mono) 40,5 px, peso 400, frase descritiva | sans própria (CursorGothic) **26 px**, peso 400 | Inter **104 px**, peso 500, com o símbolo da marca no meio da frase |
| Texto | Inter 15–18 px | CursorGothic 14–16 px + **Berkeley Mono 12 px** (a fonte mais usada: 184 elementos) | Inter 12–16 px |
| Raio de borda | **0 px** (277 de 281 elementos) | 0–4 px; botões em pílula | 0/4/12 px; botões em pílula |
| Gradientes | **0** | 22 (só no fundo pintado das demos) | 102 (brilho roxo na abertura, cartões coloridos) |
| Texto centralizado | **0 de 35** | 3 de 39 | 9 de 56 (só a abertura) |
| Produto na abertura | 4 cartões com o app, a TUI, o celular e o SDK reais | **interface real e interativa** (app + CLI) | **preview interativo do app**, em largura total |
| Altura | 4,7k px | 8,4k px | 11,8k px |
| Modo claro | sim | sim | sim |
| Celular (título) | 39 px mono | 24 px | 48 px |

## O que os torna autênticos

### OpenCode — "parece uma ferramenta, não um anúncio"
- **Tipografia mono como identidade.** O título é uma frase descritiva e seca ("O agente de codificação de código aberto"), sem adjetivos.
- **Nada decorativo:** zero gradientes, zero cantos arredondados, botões retangulares chapados. A decoração é o próprio produto (TUI real, app real, trecho de SDK real).
- **Layout de documento técnico:** coluna de rótulo à esquerda ("O que é OpenCode?", "Comece", "Código aberto") e conteúdo à direita. Nada é centralizado.
- **Lista de recursos em texto puro**, duas colunas: título curto + uma frase. Sem ícone em cartão.
- **Números verificáveis:** estrelas no GitHub, contribuidores, licença MIT e link para o repositório.
- **Instalar/Baixar logo na abertura**, mais os passos 01/02/03 de "Comece".
- A navegação numerada `[1] Docs` é a assinatura deles, então **não copiamos**.

### Cursor — "o produto real ocupa a tela"
- **O título é pequeno (26 px).** Quem domina a abertura é a **interface real e interativa** (app + CLI) sobre uma pintura neutra.
- **Mono em todos os detalhes de produto** (Berkeley Mono 12 px é a fonte mais frequente), sans discreta no texto.
- **Paleta quente e contida**, quase monocromática, com um único acento âmbar.
- **Depoimentos com nome, cargo e empresa reais** e logos de clientes reais. Changelog e blog com datas.
- **Microinterações sutis:** a demo responde ao uso, sem animação gratuita na rolagem.
- Grade precisa: 1300 px de largura útil e espaçamento constante.

### OpenBot — "o app de verdade, grande, e uma marca que é um glifo"
- **Símbolo simples e memorável**: um quadrado arredondado com dois "olhos", que entra no meio do título como se fosse uma letra. A marca funciona como caractere.
- **Preview interativo do app em largura total** logo abaixo da abertura, com conversas, tarefas e nomes de modelos reais. É o produto, não uma ilustração.
- Título enorme (104 px), mas **com conteúdo**: diz o que é ("Conheça o OpenBot") e o subtítulo nomeia exatamente o que roda (Codex, Claude, Gemini, Grok).
- Selo "Disponível para macOS · Windows · Linux · iOS · Android" e "Baixar para Windows" detectando o sistema: fatos concretos.
- Rodapé longo com páginas reais (Licença, CLA, Commercial license, DPA, comparações).
- Cuidado: o brilho roxo e os cartões pastel funcionam *para eles* porque a marca é lúdica. Para um scanner de segurança, copiar isso viraria o "gradiente chamativo" da lista abaixo.

## O denominador comum (o que vamos seguir)
1. **O produto real é o visual principal, em largura total** (Cursor, OpenBot): saída de terminal verdadeira e código verdadeiro, não ilustração.
2. **Mono para identidade e dados, sans neutra para ler.** Três ou quatro tamanhos de fonte, não mais.
3. **Título descritivo, não slogan inflado.** Diz o que é em até 8 palavras.
4. **Alinhado à esquerda, com coluna de rótulos.** Grade estreita, linhas finas de 1 px como divisórias.
5. **Cantos retos, sem sombra e sem gradiente.** Cor só onde tem significado (severidade, diff +/−, ✓).
6. **A instalação em uma linha aparece logo na abertura**, com abas e botão de copiar.
7. **Prova verificável:** link do GitHub, licença e a regra real em YAML. Sem número que não dê para checar.
8. **Escuro e claro**, seguindo o sistema (os três têm).
9. **A marca é um glifo** (OpenBot, OpenCode): simples o bastante para virar uma letra no título, no terminal e no favicon.

## "AI slop" — lista do que evitar
- Gradientes roxo/azul, brilho, "aurora" ou blobs no fundo; vidro fosco. (O OpenBot usa brilho, mas é coerente com uma marca lúdica. Num produto de segurança, vira enfeite.)
- Grade de 3–6 cartões arredondados com ícone de traço + título + frase genérica ("Lightning fast", "Secure by default").
- Título gigante e vazio ("Security, reimagined.") centralizado sobre um subtítulo genérico.
- Tudo centralizado, seção após seção, como em qualquer SaaS.
- **Mockups falsos** de terminal ou painel com dados inventados.
- **Números inventados**: "4.2k stars", "10,000+ devs", "99.9% accuracy", logos de clientes que não existem, depoimentos fictícios.
- Ilustração literal (cadeado, gazua, escudo, chave), textura de metal ou latão, emoji como ícone.
- Animação de entrada em cada bloco ao rolar; contadores animados.
- Selos "Trusted by" sem fonte; "AI-powered" como argumento.
- Escala tipográfica com 8 tamanhos e pesos 800/900 em tudo.

## Como isso vira o site do Lockpick
- A abertura traz uma frase técnica em mono, a instalação em abas (`npx` · `curl` · `cargo`) e, logo abaixo, a **saída real do `lockpick 0.1.0`** rodando em `examples/next-supabase-vulnerable`, capturada do binário do repositório com cores ANSI e convertida para HTML no build. O texto completo fica no HTML, sem depender de JS.
- "O que ele acha": as 24 regras reais (saída de `lockpick rules`) e pares de **código vulnerável real** com o **trecho real do laudo**.
- "Como funciona": acha → prova → corrige → reconfere, cada passo com a linha real da CLI (`proof`, diff do `fix --dry-run`, `1 → 0`).
- Open source: AGPL-3.0, link `lockpickhq/lockpick`, botão "Star on GitHub" **sem número**.
- Nada de depoimentos nem de logos de clientes: o produto ainda não lançou, e inventar isso seria exatamente o slop que o dono rejeitou.

## Logos das referências (rodada 2)

Capturadas dos cabeçalhos e favicons dos três sites. Ficam em `public/brand-refs/` e aparecem em `/logos.html`.

| | Forma | Elemento interno | Cor | Em 16 px | Wordmark |
|---|---|---|---|---|---|
| OpenCode | retângulo 4:5, cantos retos, moldura grossa (25%) | retângulo em cinza 50% | 1 cor, 2 tons | bloco com janela, legível | "opencode" em fonte de pixel mono, minúscula |
| Cursor | hexágono (cubo isométrico) sólido | uma face recortada em triângulo (seta de cursor) | 1 cor + negativo | silhueta e triângulo sobrevivem | "CURSOR" em maiúsculas, sans geométrica larga e pesada |
| OpenBot | quadrado bem arredondado, sólido | dois "olhos" rabiscados | lilás + preto | dois pontos num quadrado | "OpenBot" em sans pesada |

**Regra comum:** um contêiner sólido, **um** elemento interno grande (pelo menos 25% da marca), uma cor e um wordmark pesado. É isso que faz as três funcionarem em 16 px. Por isso as opções antigas (traço fino, detalhes pequenos) pareciam genéricas.

**Novas opções** (`scripts/build-logos.mjs`): Keyway (recomendada: bloco reto com o canal de chave em degrau), Keyway arredondada, Shear (bloco cortado na linha de corte, metade deslizada) e Open box (caixa isométrica com a tampa levantada). O wordmark novo é uma sans geométrica minúscula com traço 3.

**Decisão (2026-11-26):** o dono escolheu a **Keyway**. As outras três opções e as imagens das marcas de referência saíram do site público. As capturas de comparação continuam em `capturas-comparacao/`.

**Decisão (2026-12-29):** o dono trocou a Keyway pelo **L cortado** no site.
