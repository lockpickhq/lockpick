# Cloudflare: o Worker do getlockpick.com

O site continua sendo o Worker **`lockpick`** com o domínio `getlockpick.com`.
O que muda: antes ele só servia arquivos estáticos; agora ele também tem um
**script** (`apps/site/worker/`) que atende as rotas `/api/*` dos formulários
(lista de espera do Pro/Team e contato do Enterprise), grava as respostas num
banco **D1** e exporta a lista para você.

Os arquivos estáticos, o `_headers` (cabeçalhos de segurança) e o `_redirects`
(`/dl/...`, `/install`, atalhos) continuam exatamente como antes: o Worker só
roda para `/api/*`; todo o resto é servido direto pelos assets.

## O que mudou na configuração

| | Antes | Agora |
|---|---|---|
| Deploy | `npx wrangler deploy --assets=./dist --name lockpick` | `npx wrangler deploy`, sem argumentos (nome, script, assets e D1 vêm do `apps/site/wrangler.jsonc`); à mão, `npm run deploy` em `apps/site` (build + deploy) |
| Prévias de branch | — | `npx wrangler preview`, com o bloco `previews` do `wrangler.jsonc` (sem D1: nunca grava na lista real) |
| Script | nenhum | `worker/index.ts` (só para `/api/*`, via `run_worker_first`) |
| Página 404 | padrão da Cloudflare | `404.html` do site (`not_found_handling: "404-page"`) |
| Binding D1 | — | `DB` → banco `lockpick`, **criado sozinho no primeiro deploy** (o wrangler procura um D1 com esse nome e cria se não existir; o token do build precisa da permissão D1 Edit, passo 1); as tabelas o próprio Worker cria |
| Variáveis (públicas, no `wrangler.jsonc`) | — | `TURNSTILE_SITE_KEY`, `RATE_LIMIT_PER_HOUR` (8), `RELEASES_REPO` |
| Secrets (só no painel) | — | `TURNSTILE_SECRET`, `ADMIN_TOKEN` |

Rotas novas:

| Rota | O que faz |
|---|---|
| `POST /api/waitlist` | grava a inscrição na lista (Pro/Team) |
| `POST /api/contact` | grava o contato do Enterprise |
| `GET /api/config` | entrega a site key do Turnstile para os formulários |
| `GET /api/releases/latest` | versão e SHA-256 da última release (a página de download mostra o checksum) |
| `GET /api/admin/waitlist.csv` | exporta tudo em CSV; **só com o `ADMIN_TOKEN`** |

Anti-spam dos formulários: Cloudflare Turnstile (quando configurado), um campo
"armadilha" invisível para robôs, e limite de 8 envios por IP por hora (o IP
não é guardado: só um hash com chave, apagado depois de uma hora).

## Passo a passo (uma vez só)

Tudo pelo painel em <https://dash.cloudflare.com>, na conta onde já está o
Worker `lockpick`. Leva uns 10 minutos.

> **Importante:** o Worker `lockpick` está ligado ao GitHub (Workers Builds):
> cada merge em `main` publica o site sozinho, e cada push numa branch gera
> uma versão de prévia (é o check **Workers Builds: lockpick** do PR). **Faça
> o passo 1 antes do merge**: sem ele esse build falha (a prévia do PR já
> está falhando por isso) e o merge não publicaria o site novo. Os passos 2 e
> 3 podem vir logo depois; os formulários já funcionam sem eles (sem
> Turnstile e sem exportação).

### 1. Deixar o build criar o banco D1 (antes do merge)

O banco D1 `lockpick` é criado sozinho pelo build (e as tabelas, pelo
próprio Worker, na primeira inscrição). Só que o token que o Workers Builds
criou para o repositório só tem permissão de Workers, KV e R2, **não de D1**.
Sem essa permissão o build não consegue achar nem criar o banco e falha. Dê a
permissão uma vez:

1. No painel, ícone de perfil (canto superior direito) > **My Profile** >
   **API Tokens**.
2. Na lista, o token do Workers Builds (nome parecido com
   `lockpick build token` / `Workers Builds`) > **⋯** > **Edit**.
   (Se não souber qual é: **Workers & Pages > lockpick > Settings > Build >
   API token** mostra o nome.)
3. Em **Permissions**, **+ Add more**: `Account` · `D1` · `Edit`. Mantenha
   as permissões que já estavam.
4. **Continue to summary** > **Update token**. O valor do token não muda; não
   precisa copiar nada.
5. **Workers & Pages > lockpick > Deployments** (ou **Builds**), no build que
   falhou > **Retry build**. Ou peça para rodar de novo o check do PR.

Na próxima build aparece no log `Creating new D1 Database "lockpick"` e
`DB provisioned`. Para conferir: **Storage & Databases > D1 SQL Database**
mostra `lockpick`.

**Alternativa sem mexer no token:** crie o banco à mão em **Storage &
Databases > D1 SQL Database > Create**, nome exatamente `lockpick`, e mande o
**Database ID** para quem cuida do repositório. Ele entra como
`"database_id"` em `apps/site/wrangler.jsonc` e o build passa a só ligar o
banco existente (para isso não precisa de permissão de D1).

### 2. Criar o Turnstile (anti-spam)

1. **Turnstile > Add widget**.
2. Widget name: `getlockpick.com formulários`.
3. Hostnames: `getlockpick.com` e `www.getlockpick.com`.
4. Widget Mode: **Managed**. Pre-clearance: não. **Create**.
5. Copie as duas chaves:
   - **Site Key** (pública): vai no `apps/site/wrangler.jsonc`, em
     `"TURNSTILE_SITE_KEY"` (já está lá: `0x4AAAAAAGYUa4ZfnUWcjdV1`; se trocar
     o widget, troque aqui e faça commit).
   - **Secret Key**: vai como secret no passo 3. Nunca no repositório.

Sem a site key os formulários funcionam sem o widget. Com a site key e sem o secret, o widget aparece mas o
servidor não confere o token; configure os dois.

### 3. Secrets do Worker

**Workers & Pages > lockpick > Settings > Variables and Secrets > Add**,
tipo **Secret**, uma vez para cada:

| Nome | Valor |
|---|---|
| `TURNSTILE_SECRET` | a Secret Key do passo 2 |
| `ADMIN_TOKEN` | uma senha longa e aleatória, **com 32 caracteres ou mais** (gere abaixo) |

Para gerar o `ADMIN_TOKEN`:

```powershell
# Windows (PowerShell)
-join ((48..57) + (97..102) | Get-Random -Count 64 | ForEach-Object { [char]$_ })
```

```sh
# macOS / Linux
openssl rand -hex 32
```

Guarde o `ADMIN_TOKEN` no gerenciador de senhas: é ele que libera a
exportação. Secrets salvos no painel continuam valendo depois de cada deploy.
Sem `ADMIN_TOKEN` (ou com menos de 32 caracteres), a rota de exportação
sempre responde 401.

(Pelo terminal, o equivalente é `npx wrangler secret put TURNSTILE_SECRET` e
`npx wrangler secret put ADMIN_TOKEN`, dentro de `apps/site`.)

### 4. Publicar

O merge em `main` publica sozinho (Workers Builds). Confira uma vez em
**Workers & Pages > lockpick > Settings > Build**:

| Campo | Valor |
|---|---|
| Root directory | `apps/site` |
| Build command | `npm run build` |
| Deploy command | `npx wrangler deploy` |
| Builds for non-production branches | ligado; o comando de prévia é `npx wrangler preview` |

O **Deploy command deve ser só `npx wrangler deploy`**: nome, script, assets
(`./dist`), D1 e variáveis vêm todos do `apps/site/wrangler.jsonc`. Não passe
`--name`: um nome diferente de `lockpick` (por exemplo `lockpick-site`)
publicaria outro Worker, fora do domínio `getlockpick.com`.

**Prévias de branch (cada PR):** o Workers Builds roda `npx wrangler preview`,
que exige o bloco `"previews"` no `wrangler.jsonc` (já está lá). A prévia
recebe só as variáveis públicas, **sem o D1 e sem a site key do Turnstile**:
um PR nunca grava na lista real, e na prévia os formulários respondem
"algo deu errado" (503). As páginas, o `_headers` e o `_redirects` funcionam
normalmente. O link da prévia aparece no check **Workers Builds: lockpick** do
PR.

Os secrets do passo 3 valem na hora, sem novo deploy. Depois de colocar a
site key do Turnstile no `wrangler.jsonc` (passo 2), o próximo merge em `main`
publica. Para publicar à mão:

```sh
cd apps/site
npm ci
npx wrangler login        # só na primeira vez
npm run deploy
```

### 5. Conferir

```sh
curl -s https://getlockpick.com/api/config
# {"turnstileSiteKey":"0x4AAAA..."}

curl -s -o /dev/null -w "%{http_code}\n" https://getlockpick.com/api/admin/waitlist.csv
# 401  (sem o token, nunca abre)

curl -sI https://getlockpick.com/ | grep -i content-security-policy   # _headers continua valendo
curl -sI https://getlockpick.com/dl/latest/download/SHA256SUMS        # 302 para o GitHub
```

Depois, inscreva-se de verdade em <https://getlockpick.com/pt/lista> e
confira que o seu e-mail aparece na exportação (abaixo).

## Ver e exportar a lista

```powershell
# Windows (PowerShell)
$token = "<ADMIN_TOKEN>"
Invoke-WebRequest https://getlockpick.com/api/admin/waitlist.csv -Headers @{ Authorization = "Bearer $token" } -OutFile lockpick-leads.csv
```

```sh
# macOS / Linux
curl -fsS -H "Authorization: Bearer $ADMIN_TOKEN" https://getlockpick.com/api/admin/waitlist.csv -o lockpick-leads.csv
```

- `?kind=waitlist` ou `?kind=contact` filtra só um dos formulários.
- O arquivo abre direto no Excel / Google Sheets (UTF-8). Células que
  começariam com `=`, `+`, `-` ou `@` ganham um `'` na frente, para a
  planilha não executar fórmula enviada por alguém.
- O token vai sempre no cabeçalho, nunca na URL (para não ficar em histórico
  nem em log).
- Também dá para ver pelo painel: **D1 > lockpick > Console**,
  `SELECT * FROM leads ORDER BY id DESC;`.

Colunas: `kind` (`waitlist` ou `contact`), `email`, `plan` (`pro`, `team`,
`enterprise`), `name`, `company`, `projects`, `size`, `message`, `lang`
(`pt`/`en`), `consent_version` (versão do texto de consentimento aceito),
`created_at`, `updated_at`. Inscrever-se duas vezes no mesmo plano atualiza o
registro em vez de duplicar.

Camada extra opcional: um aplicativo do **Cloudflare Access** (Zero Trust >
Access > Applications > Self-hosted) no caminho `getlockpick.com/api/admin/*`,
liberado só para o seu e-mail. O token continua sendo exigido; o Access só
acrescenta uma segunda barreira (aí o download precisa de um Access service
token além do `ADMIN_TOKEN`).

## Pedido para apagar dados (LGPD)

Quando alguém pedir pelo `hello@getlockpick.com`, confira que o pedido veio do
mesmo e-mail e rode no **Console** do D1:

```sql
DELETE FROM leads WHERE email = 'pessoa@exemplo.com';
```

A política de privacidade (`/privacidade`, `/privacy`) promete resposta em até
15 dias.

## E-mail de confirmação (depois)

Hoje nenhum e-mail é enviado (não há provedor). O ponto de encaixe está pronto:
`apps/site/worker/notify.ts`, função `afterSubmit`, chamada depois de cada
registro salvo, sem atrasar nem quebrar a resposta. Para ligar com o
[Resend](https://resend.com) (grátis até 3.000 e-mails/mês):

1. Crie a conta, adicione o domínio `getlockpick.com` e coloque no DNS da
   Cloudflare os registros que o Resend mostrar (SPF/DKIM).
2. Crie uma API key e salve como secret `RESEND_API_KEY` no Worker.
3. Em `worker/util.ts`, acrescente `RESEND_API_KEY?: string` ao `Env`, e troque
   o corpo de `afterSubmit` por:

   ```ts
   if (!env.RESEND_API_KEY) return;
   const pt = lead.lang === "pt";
   await fetch("https://api.resend.com/emails", {
     method: "POST",
     headers: { Authorization: `Bearer ${env.RESEND_API_KEY}`, "Content-Type": "application/json" },
     body: JSON.stringify({
       from: "Lockpick <hello@getlockpick.com>",
       to: [lead.email],
       subject: pt ? "Você está na lista do Lockpick" : "You're on the Lockpick waitlist",
       text: pt
         ? "Recebemos a sua inscrição. Vamos escrever uma vez, quando o plano abrir. Para sair da lista, responda este e-mail."
         : "We got your sign-up. We'll write once, when the plan opens. To leave the list, reply to this email.",
     }),
   });
   ```

4. Deploy. A política de privacidade já diz que podemos escrever para
   confirmar; se o texto mudar, suba `CONSENT_VERSION` em `worker/forms.ts`.

## Desenvolvimento local

```sh
cd apps/site
npm run worker:dev     # build + D1 local + wrangler dev em http://localhost:8787
npm test               # build + testes da API (formulários, validação, anti-spam, admin)
node scripts/capture-forms.mjs   # teste no navegador + capturas em capturas/
```

A site key de produção só vale em `getlockpick.com`; no `localhost` o widget
dela dá erro. Para desenvolver, crie `apps/site/.dev.vars` (fora do git), que
tem prioridade sobre o `wrangler.jsonc`, com `TURNSTILE_SITE_KEY=` (vazio, sem
widget) ou com as chaves de teste da Cloudflare
(`TURNSTILE_SITE_KEY=1x00000000000000000000AA`,
`TURNSTILE_SECRET=1x0000000000000000000000000000000AA`). Para testar a
exportação, acrescente `ADMIN_TOKEN=<32+ caracteres>`. Os testes (`npm test`)
já passam essas variáveis sozinhos.
