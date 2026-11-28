# Lançamento: o que falta o dono fazer

Tudo o que dá para fazer sem conta nem segredo já está no repositório:
workflow de release, scripts de instalação, pacotes npm, crates, fórmula do
Homebrew, manifestos do winget e a configuração do site. Esta lista é o que
só você pode fazer, na ordem. Cada passo diz como conferir que funcionou.

Detalhes técnicos de cada canal: [RELEASING.md](RELEASING.md).

## 1. Site no ar (Cloudflare)

> Atualização: o site hoje é o **Worker `lockpick`** (assets estáticos + um
> script para os formulários), publicado com `npm run deploy` em `apps/site`.
> O banco D1, o Turnstile e os secrets estão em [CLOUDFLARE.md](CLOUDFLARE.md).
> O roteiro abaixo (Pages) fica como histórico; o domínio e o DNS continuam
> valendo.

Cloudflare Pages: grátis, banda ilimitada, lê `_headers` e `_redirects` do
próprio repositório (cabeçalhos de segurança, `/install`, `/install.ps1`,
`/dl/...`), HTTPS automático e builds de preview para cada PR. O repositório
privado funciona normalmente.

1. Crie uma conta em <https://dash.cloudflare.com/sign-up> (plano Free).
2. **Workers & Pages** > **Create** > aba **Pages** > **Connect to Git**.
   Autorize o app da Cloudflare no GitHub para a organização `lockpickhq`
   (basta o repositório `lockpick`) e escolha `lockpickhq/lockpick`.
3. Configuração do build:
   - Project name: `lockpick` (vira `lockpick.pages.dev`)
   - Production branch: `main`
   - Framework preset: `Astro`
   - Build command: `npm run build`
   - Build output directory: `dist`
   - Root directory (Advanced): `apps/site`
   - Environment variable: `NODE_VERSION` = `22`
4. **Save and Deploy**. Confira em `https://lockpick.pages.dev` e
   `https://lockpick.pages.dev/install`.
5. Opcional: em **Settings > Builds > Build watch paths**, inclua só
   `apps/site/*`, para mudanças só no Rust não refazerem o site.

### Domínio getlockpick.com (registrado na Hostinger)

Para usar o domínio raiz (`getlockpick.com`, sem `www`) no Pages, a Cloudflare
precisa cuidar do DNS. O domínio continua registrado e pago na Hostinger; só
os nameservers mudam.

1. Na Cloudflare: **Add a domain** > `getlockpick.com` > plano **Free**. Ela
   importa os registros DNS que já existem. **Se você usa e-mail da
   Hostinger** (`hello@getlockpick.com`), confira que os registros **MX**, o
   **TXT** do SPF (`v=spf1 ...`) e os de DKIM vieram na importação; se não,
   copie-os do painel da Hostinger antes de continuar.
2. A Cloudflare mostra dois nameservers (algo como `xxx.ns.cloudflare.com` e
   `yyy.ns.cloudflare.com`).
3. Na Hostinger: **hPanel > Domínios > getlockpick.com > DNS / Nameservers >
   Alterar nameservers** > "Usar nameservers personalizados" > cole os dois
   da Cloudflare > Salvar.
4. Espere a Cloudflare dizer que o domínio está **Active** (minutos, às vezes
   até 24 h; ela manda e-mail).
5. No projeto Pages: **Custom domains > Set up a custom domain** >
   `getlockpick.com` > Activate. Repita para `www.getlockpick.com`.
6. Redirecionar `www` para o domínio raiz: no domínio, **Rules > Redirect
   Rules > Create rule > template "Redirect from WWW to Root"** > Deploy.
7. **SSL/TLS > Edge Certificates**: ligue **Always Use HTTPS**.

Conferir (de qualquer terminal):

```sh
curl -sI https://getlockpick.com/ | grep -i content-security-policy
curl -sI https://getlockpick.com/install | grep -i content-type     # text/plain
curl -fsSL https://getlockpick.com/install | sh -s -- --help
curl -sI https://getlockpick.com/dl/latest/download/SHA256SUMS      # 302 para o GitHub
```

Alternativa sem trocar nameservers: Vercel (registro A `76.76.21.21` e CNAME
`www` para `cname.vercel-dns.com` na Hostinger). Não está configurada: a
Vercel não lê `_headers` / `_redirects`, seria preciso um `vercel.json`
equivalente.

Atenção: enquanto o repositório for privado, os links do site para o GitHub
(código, regras, CONTRIBUTING) dão 404 para visitantes.

## 2. Repositórios públicos no GitHub

O código fica privado, mas os binários precisam ser baixáveis por qualquer um.
Crie dois repositórios **públicos** vazios na organização (com sua conta, que
já é dona da org):

```sh
gh repo create lockpickhq/lockpick-releases --public --add-readme \
  --description "Prebuilt lockpick binaries. Source: https://github.com/lockpickhq/lockpick"
gh repo create lockpickhq/homebrew-tap --public --add-readme \
  --description "Homebrew tap for lockpick: brew install lockpickhq/tap/lockpick"
```

Token para o workflow publicar neles: **GitHub > Settings > Developer settings
> Personal access tokens > Fine-grained tokens > Generate new token**:

- Resource owner: `lockpickhq` (se não aparecer, permita fine-grained tokens
  em **lockpickhq > Settings > Personal access tokens**)
- Repository access: Only select repositories > `lockpick-releases` e
  `homebrew-tap`
- Permissions > Repository > **Contents: Read and write**
- Expiração: a que preferir (anote para renovar)

Salve o token em **lockpickhq/lockpick > Settings > Secrets and variables >
Actions > New repository secret** duas vezes, com os nomes
`RELEASES_TOKEN` e `HOMEBREW_TAP_TOKEN` (pode ser o mesmo valor).

## 3. npm (`npx @lockpickhq/cli scan`)

O nome `lockpick` no npm é de outra pessoa; usamos o escopo `@lockpickhq`.

1. Conta em <https://www.npmjs.com/signup> (se não tiver) com 2FA ligado.
2. Crie a organização: avatar > **Add Organization** > nome `lockpickhq` >
   plano **Free** (pacotes públicos ilimitados).
3. Token: avatar > **Access Tokens > Generate New Token > Granular Access
   Token**: Packages and scopes > **Read and write**, escopo `@lockpickhq`
   (ou "All packages"); Organizations > `lockpickhq` > Read and write; marque
   **Bypass two-factor authentication** (o CI não digita o código).
4. Secret no repositório: `NPM_TOKEN`.

Conferir depois do primeiro release: `npx @lockpickhq/cli --version`.

## 4. crates.io (`cargo install lockpick-cli`)

1. Entre em <https://crates.io> com o GitHub e confirme o e-mail em
   **Account Settings**.
2. **API Tokens > New Token**: escopos `publish-new` e `publish-update`.
3. Secret no repositório: `CARGO_REGISTRY_TOKEN`.

## 5. Publicar a versão 0.1.0

Com o site no ar (os instaladores baixam por `getlockpick.com/dl`) e os
secrets salvos, depois do merge deste PR em `main`:

```sh
git checkout main && git pull
git tag -a v0.1.0 -m "lockpick 0.1.0"
git push origin v0.1.0
```

Acompanhe em **Actions > Release**. Cada canal sem secret é pulado com um
aviso, e dá para rodar de novo depois (Re-run failed jobs). Para ensaiar
antes, sem publicar nada: **Actions > Release > Run workflow**.

Conferir:

```sh
curl -fsSL https://getlockpick.com/install | sh            # Linux / macOS
irm https://getlockpick.com/install.ps1 | iex              # Windows
npx @lockpickhq/cli --version
brew install lockpickhq/tap/lockpick
cargo install lockpick-cli
```

## 6. winget (opcional, depois do release)

Baixe o artefato `package-manifests` da execução do Release, e no Windows:

```powershell
winget install wingetcreate
wingetcreate submit --token <token do GitHub com public_repo> package-manifests\winget\manifests\l\LockpickHQ\Lockpick\0.1.0
```

Isso abre um PR em `microsoft/winget-pkgs`; a revisão da Microsoft leva de
horas a alguns dias. Depois: `winget install LockpickHQ.Lockpick`.

## 7. No fim: abrir o código

Decisão sua, junto com o CNPJ. Quando abrir, siga "When the source goes
public" em [RELEASING.md](RELEASING.md#where-the-binaries-live) (duas linhas
em `_redirects` e uma variável) e, se quiser, ligue `--provenance` no npm.
