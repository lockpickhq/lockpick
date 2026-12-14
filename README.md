<p align="center">
  <a href="https://getlockpick.com">
    <img src="apps/site/public/og-pt.png" alt="Lockpick: o scanner de segurança para apps feitos com IA" width="720">
  </a>
</p>

<p align="center">
  <strong>A gente abre as fechaduras do seu app antes dos invasores.</strong>
</p>

<p align="center">
  <a href="https://github.com/lockpickhq/lockpick/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/lockpickhq/lockpick/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/lockpickhq/lockpick-releases/releases/latest"><img alt="Última versão" src="https://img.shields.io/github/v/release/lockpickhq/lockpick-releases?label=vers%C3%A3o"></a>
  <a href="LICENSE"><img alt="Licença: AGPL-3.0" src="https://img.shields.io/badge/licen%C3%A7a-AGPL--3.0-blue"></a>
</p>

<p align="center">
  <a href="https://getlockpick.com">Site</a> ·
  <a href="https://getlockpick.com/pt/docs">Documentação</a> ·
  <a href="https://getlockpick.com/pt/download">Baixar</a> ·
  <a href="https://github.com/lockpickhq/lockpick-releases/releases">Versões</a> ·
  <a href="CHANGELOG.md">Novidades</a>
</p>

---

## O que é

O Lockpick é um scanner de segurança para apps feitos com ferramentas de IA
(Lovable, Bolt, Cursor, Claude, v0) na pilha de sempre: Next.js, React ou
Vite, Supabase ou Firebase, Vercel ou Netlify, Stripe. Ele roda na sua
máquina e:

- **acha** as falhas típicas desses apps: chave secreta no front, tabela do
  Supabase sem RLS, regras do Firebase abertas, webhook de pagamento sem
  assinatura, rota de IA sem limite, dependência com falha conhecida;
- **prova** cada uma, com o arquivo, a linha e o que um invasor consegue
  fazer com ela, em português claro (ou em inglês);
- **corrige** as mais comuns com um diff que você revisa antes;
- **confere de novo** depois de corrigir, para mostrar que a falha fechou.

Vem em dois jeitos com o mesmo motor: a **CLI** `lockpick`, para quem usa
terminal e CI, e o **app desktop**, para quem prefere arrastar a pasta e ler
o laudo.

<!-- Captura do app desktop. Troque os dois caminhos abaixo pelas capturas novas do redesenho quando chegarem. -->
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="apps/desktop/tests/__screenshots__/linux/screen-overview-dark-pt.png">
    <img alt="O app desktop do Lockpick: painel de um projeto com nota F, pontuação por área, as 3 coisas para fazer agora e o caminho do invasor" src="apps/desktop/tests/__screenshots__/linux/screen-overview-light-pt.png" width="860">
  </picture>
</p>

> O Lockpick é uma checagem automática de falhas comuns. Ele não prova que
> um app é seguro, não é um pentest e nunca diz que um app está "100%
> seguro".

## Instalação

### CLI

```sh
# Linux e macOS
curl -fsSL https://getlockpick.com/install | sh

# Windows (PowerShell)
irm https://getlockpick.com/install.ps1 | iex

# Homebrew (macOS e Linux)
brew install lockpickhq/tap/lockpick
```

Os scripts de instalação não pedem administrador: conferem o SHA-256 do
download (e a assinatura Sigstore, quando o `cosign` está instalado) e põem
o `lockpick` em `~/.local/bin` ou em `%LOCALAPPDATA%\lockpick\bin`. Há
binários prontos para Windows, macOS e Linux, em x64 e arm64, na
[página de versões](https://github.com/lockpickhq/lockpick-releases/releases).
Para atualizar depois: `lockpick update`.

Do código-fonte (Rust 1.82+ e um compilador C):

```sh
git clone https://github.com/lockpickhq/lockpick && cd lockpick
cargo install --path crates/cli
```

### App desktop

Baixe o instalador em [getlockpick.com/pt/download](https://getlockpick.com/pt/download)
ou na [página de versões](https://github.com/lockpickhq/lockpick-releases/releases/latest):

| Sistema | Arquivo |
|---|---|
| Windows (x64) | `lockpick-desktop-windows-x64-setup.exe` ou `.msi` |
| macOS (Apple Silicon e Intel) | `lockpick-desktop-macos-universal.dmg` |
| Linux (x86_64) | `.AppImage`, `.deb` ou `.rpm` |

Os instaladores ainda não têm assinatura de código: no primeiro uso o
Windows (SmartScreen) e o macOS (Gatekeeper) pedem para confirmar.

## Como usar

Na pasta do seu projeto:

```sh
lockpick scan
```

Com o projeto de exemplo deste repositório
(`lockpick --lang pt scan examples/next-supabase-vulnerable`), o começo do
laudo fica assim:

```text
  ▚ lockpick 0.3.1 · varredura local · nada sai desta máquina
  Conferi   15 arquivos · 1 arquivo SQL (3 tabelas) · 6 pacotes · 34 regras · 216 ms

   F   NOTA F · 36 de 100
       16 problemas em 21 lugares

  Segredos         ██░░░░░░░░   16  ■ crítica  Segredo guardado numa variável de ambiente públi…
  Dados            ██░░░░░░░░   20  ■ crítica  Código de navegador usa a service_role / API adm…
  Pagamentos       ████░░░░░░   40  ■ crítica  Webhook da Stripe não confere a assinatura

  ■ CRÍTICA   Tabela do Supabase sem Row Level Security (RLS)
              LP-SUPA-001 · supabase/migrations/20240501120000_init.sql:11
              ▶ 11 │ create table public.orders (
              como   Rode `alter table <tabela> enable row level security;` e crie policies que…
```

Depois, veja a correção sem gravar nada:

```sh
lockpick fix --dry-run
```

```text
  ✓ LP-SEC-009     4 → 0  Segredo guardado numa variável de ambiente pública (do navegador)
  ✓ LP-STRIPE-001  1 → 0  Webhook da Stripe não confere a assinatura
  ✓ LP-SUPA-001    1 → 0  Tabela do Supabase sem Row Level Security (RLS)

  Corrigido e reconferido. Nota  F  →  D   36 → 46/100 · ainda 12 brechas

  Ainda depende de você
  • Gere uma nova chave no painel do provedor (a de lib/stripe.ts já vazou) …
  • Aplique supabase/migrations/…_lockpick_enable_rls.sql no banco (`supabase db push`) …
```

Sem `--dry-run`, o Lockpick pergunta antes de gravar, guarda os arquivos
originais e varre de novo a partir do disco. `lockpick undo` desfaz.

Outros comandos úteis:

| Comando | Para quê |
|---|---|
| `lockpick ui` | navegar pelos achados e corrigir um a um no terminal |
| `lockpick watch` | varrer de novo a cada vez que você salva |
| `lockpick explain LP-SUPA-001` | explicar uma regra em linguagem simples |
| `lockpick scan --json` / `--sarif` | saída para máquinas (SARIF 2.1.0 para o GitHub code scanning) |
| `lockpick scan --format html -o laudo.html` | o laudo como documento (`html` ou `md`; `pdf` no app desktop e no `cargo install`) |
| `lockpick ci --baseline origin/main` | no CI, falhar só com o que o pull request trouxe de novo |
| `lockpick init --workflow` | escrever `.github/workflows/lockpick.yml`: a [action oficial](docs/agents/github-action.md), fixada num commit, na versão deste binário |
| `lockpick hook install` | bloquear commits com achado crítico ou alto |
| `lockpick db update` | baixar a base completa de alertas OSV (assinada) |

Códigos de saída: `0` nada acima de `--fail-on` (padrão: `high`), `1` achados
acima dele, `2` erro. Use `--lang pt` (ou `LOCKPICK_LANG=pt`) para tudo em
português. A referência completa está em
[getlockpick.com/pt/docs](https://getlockpick.com/pt/docs) e em
`lockpick <comando> --help`.

## Como funciona

Um motor só, em Rust ([`crates/engine`](crates/engine)), usado pela CLI e
pelo app desktop:

1. **Lê a pasta** respeitando o `.gitignore` (para saber o que vai para o
   git) e o `.lockpickignore`, e classifica cada arquivo: `.env`, saída de
   build, código que vai para o navegador.
2. **Roda 34 regras** de segredos, Supabase, Firebase, rotas de API, IA,
   pagamentos, dependências e configuração, com expressões regulares e
   análise sintática ([tree-sitter](https://tree-sitter.github.io)) de
   JS/TS/TSX e SQL.
3. **Refaz as migrações do Supabase** em ordem para saber o estado final de
   cada tabela, policy e view.
4. **Confere as dependências** (`package-lock.json`, `pnpm-lock.yaml`,
   `yarn.lock`, `bun.lock`) contra uma base de alertas [OSV](https://osv.dev)
   embutida no binário.
5. **Dá a nota** de A a F por área e, ao corrigir, aplica o diff em memória
   e varre de novo para provar que o achado sumiu.

As regras são arquivos YAML em [`crates/engine/rules/`](crates/engine/rules),
cada uma com seus casos de teste. `lockpick rules` lista todas.

## Segurança e privacidade

- **Seu código não sai da máquina.** A varredura é toda local, sem conta e
  sem telemetria. Funciona offline.
- **A CLI só usa a rede quando você pede:** `lockpick update` e
  `lockpick db update` baixam e conferem a assinatura do que baixam;
  `lockpick ci --comment` fala com a API do GitHub apenas para comentar no
  pull request.
- **No app desktop, nada conecta antes de você autorizar.** Atualizações, a base de
  alertas e a conexão com o GitHub são recursos separados, cada um com seu
  interruptor em Configurações e uma lista fixa de endereços. O token do
  GitHub fica no cofre de senhas do sistema.
- **As chaves encontradas aparecem sempre mascaradas** em toda saída.
- **Releases verificáveis:** `SHA256SUMS` assinado com Sigstore e minisign,
  SBOMs em CycloneDX, e o CI confere que o binário Linux da CLI é
  reprodutível byte a byte.

Achou uma vulnerabilidade no próprio Lockpick? Veja [SECURITY.md](SECURITY.md).

## Contribuir

Contribuições são bem-vindas, principalmente regras novas. O
[CONTRIBUTING.md](CONTRIBUTING.md) explica como montar o ambiente, rodar os
testes e escrever uma regra. Todo pull request precisa da assinatura do
[CLA](CLA.md), coletada automaticamente no próprio PR. Siga o
[código de conduta](CODE_OF_CONDUCT.md).

## Licença

O motor, a CLI, as regras e o app desktop estão sob a
[GNU Affero General Public License v3.0](LICENSE) (`AGPL-3.0-only`). As
contribuições exigem o [CLA](CLA.md), o que permite oferecer também uma
[licença comercial](COMMERCIAL.md) a quem não pode usar a AGPL.

Os SDKs e integrações de CI que vierem a ser publicados como pacotes
separados, chamando a CLI em vez de embutir o motor, serão Apache-2.0. Hoje
nenhum pacote deste repositório usa Apache-2.0.

"Lockpick", o logo e o selo "Verified by Lockpick" são marcas e **não** estão
licenciados pela AGPL; forks precisam de outro nome. Veja
[TRADEMARKS.md](TRADEMARKS.md).

---

<p align="center">
  <a href="https://getlockpick.com">getlockpick.com</a> ·
  <a href="https://getlockpick.com/pt/docs">docs</a> ·
  <a href="https://github.com/lockpickhq/lockpick-releases/releases">releases</a>
</p>
