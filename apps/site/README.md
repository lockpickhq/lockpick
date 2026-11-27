# getlockpick.com

Site do Lockpick: landing em inglês (`/`) e português (`/pt/`), mais a página de marca (`/logos.html`). Astro estático, sem framework no cliente (um script pequeno embutido no HTML para abas, copiar, tema e o "replay" do terminal; a página funciona sem JS).

```sh
cd apps/site
npm install
npm run dev        # http://localhost:4321
npm run build      # gera dist/ (HTML estático)
npm run preview    # serve dist/
```

## De onde vem o conteúdo

Nada no terminal do site é escrito à mão:

- `src/data/cli/*.ansi`: saída real do binário `lockpick` (com as cores ANSI) rodando nos apps de `examples/`, em EN e PT. `src/lib/ansi.ts` converte as cores para HTML no build. Para gravar de novo depois de mudar o motor:

  ```sh
  cargo build --release
  LOCKPICK_ROOT=../.. npm run capture-cli          # usa target/release/lockpick
  # ou: LOCKPICK_BIN=/caminho/do/lockpick LOCKPICK_ROOT=/raiz/do/repo npm run capture-cli
  ```

- `src/data/cli/rules.{en,pt}.json`: saída de `lockpick rules --json`.
- `src/data/rules.json`: título, explicação, correção, gravidade e categoria de cada regra, copiados de `crates/engine/rules/*.yaml` por `npm run capture-rules`. A seção "O que ele encontra" é gerada a partir daqui.
- `src/data/examples/`: os arquivos vulneráveis reais de `examples/` e trechos reais das regras de `crates/engine/rules/`.

A CLI já mascara as chaves (`eyJhbGciOi…lYWw`), e a "prova" só mostra contagens e nomes de colunas.

## Marca

A logo oficial é a **Keyway** (escolhida pelo dono em 2026-11-26): um bloco sólido com o canal de chave em degrau. No terminal ela aparece como `▚`.

- `npm run build-logos` gera tudo a partir de `scripts/build-logos.mjs`: em `public/brand/` ficam o símbolo, o logo (lockup), o wordmark e os ícones de app, nas versões `currentColor`, `-on-dark` e `-on-light`. Em `public/` ficam `favicon.svg`, `favicon-32.png`, `apple-touch-icon.png`, `icon-192.png`, `icon-512.png` e `site.webmanifest`.
- `npm run build-og` gera as imagens de prévia de link (`public/og-en.png`, `public/og-pt.png`) com as fontes e o logo do site. Precisa de um Chromium do Playwright.
- O README do repositório usa `public/brand/lockup-on-{dark,light}.svg`.
- Página de marca pública: `/logos.html`, com usos, cores e downloads.

## Referências e comparação

- `REFERENCIAS.md`: estudo de opencode.ai/br, cursor.com/pt-BR e openbot.run/pt, mais a lista de "AI slop" a evitar.
- `capturas-comparacao/`: capturas lado a lado e resultados do Lighthouse.
