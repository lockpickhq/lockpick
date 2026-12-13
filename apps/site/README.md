# getlockpick.com

Site do Lockpick: landing em inglês (`/`) e português (`/pt/`), página de download (`/download`, `/pt/download`), lista de espera (`/waitlist`, `/pt/lista`), contato Enterprise (`/contact`, `/pt/contato`), privacidade (`/privacy`, `/privacidade`), termos (`/terms`, `/termos`), reembolso (`/refunds`, `/reembolso`) e a página de marca (`/logos.html`). Astro estático, sem framework no cliente (scripts pequenos para abas, copiar, tema, o "replay" do terminal, os formulários e a detecção do sistema no download; as páginas funcionam sem JS, só os formulários pedem JS).

Os formulários postam para um Cloudflare Worker (`worker/`) que grava num banco D1. Ver [docs/CLOUDFLARE.md](../../docs/CLOUDFLARE.md).

```sh
cd apps/site
npm install
npm run dev        # http://localhost:4321
npm run build      # gera dist/ (HTML estático)
npm run preview    # serve dist/
```

Com o Worker (API dos formulários) e um D1 local:

```sh
npm run worker:dev # http://localhost:8787, site + /api/*
npm test           # build + testes ponta a ponta da API em wrangler dev
node scripts/capture-forms.mjs   # navegador: preenche os formulários e salva capturas em capturas/
```

## Deploy

O site é o Cloudflare Worker `lockpick` (domínio `getlockpick.com`): os arquivos de `dist/` como assets estáticos, mais o script `worker/index.ts` só para `/api/*`. Configuração em `wrangler.jsonc`. O Worker está ligado ao repositório (Workers Builds): cada merge em `main` publica sozinho.

```sh
npm run deploy     # build + wrangler deploy (cria o D1 na primeira vez)
```

O que configurar na Cloudflare (banco D1, Turnstile, secrets `TURNSTILE_SECRET` e `ADMIN_TOKEN`), como exportar a lista e como apagar dados de alguém: [docs/CLOUDFLARE.md](../../docs/CLOUDFLARE.md).

- `worker/`: `forms.ts` (lista de espera e contato: validação, honeypot, limite por IP, Turnstile, gravação), `admin.ts` (`/api/admin/waitlist.csv`, protegido pelo `ADMIN_TOKEN`), `releases.ts` (versão e SHA-256 da última release para a página de download), `notify.ts` (ponto para plugar o e-mail de confirmação).
- `migrations/`: o esquema do D1 (o Worker também o aplica sozinho, `worker/schema.ts`).

- `public/_headers`: cabeçalhos de segurança (CSP, HSTS com preload, `frame-ancestors 'none'`, etc.) e `text/plain` para os instaladores. `scripts/postbuild.mjs` coloca na CSP o hash de cada `<script>` e `<style>` inline e troca os atributos `style=""` (o Shiki gera um por token) por classes num CSS gerado: a CSP não tem `'unsafe-inline'` nem para script nem para estilo. `node scripts/test-static.mjs` (CI) confere os cabeçalhos, que cada página funciona sob a CSP e que todo link interno e toda âncora existem; `scripts/test-worker.mjs` confere os cabeçalhos servidos pelo Worker.
- **Docs** (`/docs`, `/pt/docs`): Starlight, com o conteúdo em `src/content/docs/docs/` e `src/content/docs/pt/docs/` e o visual v2 em `src/styles/docs.css`. A busca é o Pagefind, gerado no build e rodando no navegador (nada vai para servidor de busca). Duas páginas são geradas do código: **Comandos** (a `--help` real de cada comando, gravada por `npm run capture-cli` em `src/data/cli/help.json`) e **Erros** (cada `LP-E0xx` com a mensagem e a dica que a CLI imprime, lidas de `crates/cli/src/errors.rs`). O `test-static` falha se faltar a âncora `#lp-e0xx` de algum código. O Pagefind compila WebAssembly, então só `/docs*`, `/pt/docs*` e `/pagefind/*` recebem `'wasm-unsafe-eval'`, numa CSP que é a do site com esse único acréscimo (o teste confere).
- `/schema/lockpick.toml.json`: cópia de `crates/cli/schema/lockpick.toml.json`, o esquema para o qual o `lockpick.toml` aponta. O `test-static` confere que é igual.
- `/changelog` e `/pt/changelog` mostram o `CHANGELOG.md` do repositório; `/security` e `/pt/seguranca` mostram o `SECURITY.md` (metade em inglês ou em português), com os atalhos para reportar, conferir a assinatura e o hall da fama (`src/data/hall-of-fame.json`). `/.well-known/security.txt` segue a RFC 9116; o teste falha quando faltam menos de 30 dias para o `Expires`, então renove-o uma vez por ano.
- Páginas legais: `/terms` e `/termos`, `/refunds` e `/reembolso` (texto em `src/legal.ts`), `/privacy` e `/privacidade`. **Quem vende** (razão social, CNPJ, endereço) fica em `src/company.ts`, preenchido só pelo dono; enquanto um campo estiver vazio a linha não aparece e o build avisa.
- `public/_redirects`: `/dl/...` aponta para os binários publicados (ver [docs/RELEASING.md](../../docs/RELEASING.md)) e alguns atalhos.
- `public/install` e `public/install.ps1`: os instaladores servidos em `getlockpick.com/install` e `/install.ps1`, testados em `packaging/test/`.
- `src/pages/404.astro`: página de erro (`not_found_handling: "404-page"` no `wrangler.jsonc`).
- Desktop: a página de download aponta para `/dl/latest/download/lockpick-desktop-<sistema>-<arch>.<ext>`, nomes fixos publicados pelo workflow de release (`desktop` em `.github/workflows/release.yml`). Se a última release ainda não tiver os instaladores, a página avisa e desliga os links.

## De onde vem o conteúdo

Nada no terminal do site é escrito à mão:

- `src/data/cli/*.ansi`: saída real do binário `lockpick` (com as cores ANSI) rodando nos apps de `examples/`, em EN e PT. `src/lib/ansi.ts` converte as cores para HTML no build. Para gravar de novo depois de mudar o motor:

  ```sh
  cargo build --release
  LOCKPICK_ROOT=../.. npm run capture-cli          # usa target/release/lockpick
  # ou: LOCKPICK_BIN=/caminho/do/lockpick LOCKPICK_ROOT=/raiz/do/repo npm run capture-cli
  ```

- `src/data/cli/rules.{en,pt}.json`: saída de `lockpick rules --json`.
- `/rules/<id>` e `/pt/regras/<id>`: uma página por regra, gerada no build direto de `crates/engine/rules/*.yaml` (formato 2, `src/lib/rules.ts`): os três níveis de explicação, o ataque, a correção, um caso que a regra aponta e um que não aponta (os testes da própria regra) e as referências. Regra nova ganha página sem passo de cópia; `test-static` falha se alguma regra ficar sem página em algum idioma.
- A landing (`src/components/Landing.astro`, texto em `src/i18n-landing.ts`) parte do protótipo `design/v0.3/site/landing.html` com o redesenho da auditoria do site de 2026-12-12: títulos em Geist sans, mono só em código, botão principal claro, o vermelho como única ênfase (`src/styles/site-tokens.css`, por cima dos tokens v2 de `@lockpick/tokens`). A página inteira usa um exemplo só, o app `examples/next-supabase-vulnerable`: o caminho do invasor (arquivo, linha e o patch que o `lockpick fix` grava, cortado da gravação), a reconferência e o achado do terminal vêm das gravações da CLI; os números (regras, recall, precisão, apps do benchmark) são lidos de `crates/engine/rules/` e `bench/baseline.json` no build (`src/lib/facts.ts`).
- `public/landing/`: capturas do app desktop real no mesmo exemplo, em 2×, feitas do catálogo visual do desktop (`apps/desktop`, `npm run dev` e `?state=screen-overview&theme=dark&lang=pt|en` numa janela de 1280×820 com deviceScaleFactor 2). `app-overview.<lang>.{1280,2560}.webp` é a janela inteira do hero; `app-score.<lang>.webp` é o recorte do card da nota que o celular recebe no lugar dela; `app-route.<lang>.webp` é o painel do caminho do invasor, no card do Desktop.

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
