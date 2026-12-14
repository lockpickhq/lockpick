# next-supabase-vulnerable

Laudo de segurança · 9 de dezembro de 2026 · Lockpick 0.3.1

## Resumo

**Nota geral: F · 36/100**

> Este app tem falhas que expõem dados, chaves ou dinheiro agora. Corrija os itens críticos antes de mostrar o app a qualquer pessoa.

- Encontramos 16 problemas diferentes, em 21 pontos do código.
- 11 são críticos: alguém consegue explorar hoje, sem conhecimento especial.
- 8 desses pontos têm correção automática no Lockpick; os outros vêm com o passo a passo.

| Crítica | Alta | Média | Baixa |
|---:|---:|---:|---:|
| 11 | 6 | 2 | 2 |

## Nota por categoria

| | nota | | |
|---|---:|:---:|---|
| Dados | 20 | F | 5 · crítica |
| Segredos | 16 | F | 8 · crítica |
| Rotas e acesso | 46 | D | 2 · alta |
| Pagamentos | 40 | D | 1 · crítica |
| Dependências | 31 | F | 2 · crítica |
| Configuração | 38 | F | 3 · crítica |
| Custo de IA | 100 | A+ | Nenhum achado. |

## Achados

### .env ou .git publicado junto com o site · `LP-CFG-002`

**Crítica** · Configuração · 1 local

**O que está errado.** Arquivos dentro de public/, static/ ou da pasta de build são entregues a quem pedir. Um `.env` ali entrega suas chaves em https://seu-site/.env; uma pasta `.git` deixa atacantes baixarem todo o seu código e histórico. Robôs pedem esses caminhos em todos os sites.

**Como um invasor usaria.** Roda um robô que pede /.env e /.git/config a todo site que encontra. O seu responde com o arquivo: primeiro as chaves, depois o código inteiro.

**Como corrigir.** Apague o arquivo ou a pasta do diretório publicado, garanta que o servidor de arquivos estáticos bloqueia arquivos com ponto, publique de novo e troque qualquer chave que estava ali.

- `public/.env.production:1`: `public/.env.production` é publicado junto com o seu site.

  ```text
  >   1  NEXT_PUBLIC_SITE_URL=https://demo-shop.example.com
      2  
  ```

  A prova: Qualquer pessoa pode baixá-lo: curl https://&lt;seu-site\>/.env.production

  Por que isso é um achado?

  - A linha 1 tem `NEXT_PUBLIC_SITE_URL=https://demo-shop.example.com`.
  - `public/.env.production` é publicado junto com o seu site.


Saiba mais: <https://owasp.org/www-project-web-security-testing-guide/latest/4-Web_Application_Security_Testing/02-Configuration_and_Deployment_Management_Testing/04-Review_Old_Backup_and_Unreferenced_Files_for_Sensitive_Information>

### Dependência com falha conhecida · `LP-DEP-001`

**Crítica** · Dependências · 2 locais

**O que está errado.** Um pacote instalado neste projeto tem uma falha conhecida publicamente \(CVE / alerta do GitHub\). Atacantes varrem a internet atrás de apps com versões vulneráveis, principalmente de frameworks como o Next.js, porque o ataque já está pronto.

**Como um invasor usaria.** Descobre a versão que o seu site usa, baixa o exploit público daquele alerta e o aponta para o seu site.

**Como corrigir.** Atualize para a versão corrigida indicada \(`npm install <pacote>@<versão>` ou o equivalente no pnpm/yarn/bun\), rode os testes e publique de novo. O Lockpick consulta uma cópia offline dos alertas; use `--osv-db <pasta>` com um export do OSV para cobertura completa.

- `package.json:10`: next@14.1.0 tem 36 falhas conhecidas: GHSA-2464-fhr4-w9xw \(critical\): Next.js: Unauthenticated Remote Code Execution in Image Optimization API when SVG files are used; GHSA-2xp9-vwfh-vxw4 \(critical\): Next.js: Unauthenticated Remote Code Execution in Image Optimization API when AVIF files are used; CVE-2025-29927 \(critical\): Authorization Bypass in Next.js Middleware; CVE-2026-75604 \(critical\): Next.js: Unauthenticated Remote Code Execution on windows-hosted servers; CVE-2026-44573 \(high\): Next.js has a Middleware / Proxy bypass in Pages Router applications using i18n; GHSA-5j59-xgg2-r9c4 \(high\): Next has a Denial of Service with Server Components - Incomplete Fix Follow-Up; CVE-2024-51479 \(high\): Next.js authorization bypass vulnerability; GHSA-8h8q-6873-q5fj \(high\): Next.js Vulnerable to Denial of Service with Server Components; CVE-2026-44578 \(high\): Next.js vulnerable to server-side request forgery in applications using WebSocket upgrades; CVE-2024-34351 \(high\): Next.js Server-Side Request Forgery in Server Actions; CVE-2024-46982 \(high\): Next.js Cache Poisoning; GHSA-h25m-26qc-wcjf \(high\): Next.js HTTP request deserialization can lead to DoS when using insecure React Server Components; CVE-2026-64641 \(high\): Next.js: Denial of Service in App Router using Server Actions; GHSA-mwv6-3258-q52c \(high\): Next Vulnerable to Denial of Service with Server Components; CVE-2026-94482 \(high\): Next.js: Denial of Service in App Router using Server Actions; CVE-2026-64645 \(high\): Next.js: Server-Side Request Forgery in rewrites via attacker-controlled destination hostname; GHSA-q4gf-8mx6-v5v3 \(high\): Next.js has a Denial of Service with Server Components; CVE-2026-27980 \(medium\): Next.js: Unbounded next/image disk cache growth can exhaust storage; CVE-2025-57822 \(medium\): Next.js Improper Middleware Redirect Handling Leads to SSRF; CVE-2026-64647 \(medium\): Next.js: Cache confusion of response bodies for requests with bodies containing invalid UTF-8 byte sequences; CVE-2026-64646 \(medium\): Next.js: Unbounded Server Action payload in Edge runtime; CVE-2026-64648 \(medium\): Next.js: Cache confusion of response bodies for requests with bodies; CVE-2024-56332 \(medium\): Next.js Allows a Denial of Service \(DoS\) with Server Actions; CVE-2026-64643 \(medium\): Next.js: Unauthenticated disclosure of internal Server Function endpoints; CVE-2025-59471 \(medium\): Next.js self-hosted applications vulnerable to DoS via Image Optimizer remotePatterns configuration; CVE-2026-44581 \(medium\): Next.js vulnerable to cross-site scripting in App Router applications using CSP nonces; CVE-2025-57752 \(medium\): Next.js Affected by Cache Key Confusion for Image Optimization API Routes; CVE-2024-47831 \(medium\): Denial of Service condition in Next.js image optimization; CVE-2026-29057 \(medium\): Next.js: HTTP request smuggling in rewrites; CVE-2026-44580 \(medium\): Next.js has cross-site scripting in beforeInteractive scripts with untrusted input; CVE-2026-44577 \(medium\): Next.js has a Denial of Service in the Image Optimization API; CVE-2026-119348 \(medium\): Next.js: Cross-client response injection and disclosure in self-hosted Next.js applications forwarding fetched responses; CVE-2025-55173 \(medium\): Next.js Content Injection Vulnerability for Image Optimization; CVE-2026-44572 \(low\): Next.js's Middleware / Proxy redirects can be cache-poisoned; CVE-2025-32421 \(low\): Next.js Race Condition to Cache Poisoning; CVE-2026-44582 \(low\): Next.js vulnerable to cache poisoning via collisions in React Server Component cache-busting

  ```text
      9    "dependencies": {
  >  10      "next": "14.1.0",
     11      "react": "18.2.0",
  ```

  A prova: Versão instalada 14.1.0 \(de package-lock.json\). Corrigido na 15.5.29: rode `npm install next@15.5.29`.

  Por que isso é um achado?

  - A linha 10 tem `"next": "14.1.0",`.
  - next@14.1.0 tem 36 falhas conhecidas: GHSA-2464-fhr4-w9xw \(critical\): Next.js: Unauthenticated Remote Code Execution in Image Optimization API when SVG files are used; GHSA-2xp9-vwfh-vxw4 \(critical\): Next.js: Unauthenticated Remote Code Execution in Image Optimization API when AVIF files are used; CVE-2025-29927 \(critical\): Authorization Bypass in Next.js Middleware; CVE-2026-75604 \(critical\): Next.js: Unauthenticated Remote Code Execution on windows-hosted servers; CVE-2026-44573 \(high\): Next.js has a Middleware / Proxy bypass in Pages Router applications using i18n; GHSA-5j59-xgg2-r9c4 \(high\): Next has a Denial of Service with Server Components - Incomplete Fix Follow-Up; CVE-2024-51479 \(high\): Next.js authorization bypass vulnerability; GHSA-8h8q-6873-q5fj \(high\): Next.js Vulnerable to Denial of Service with Server Components; CVE-2026-44578 \(high\): Next.js vulnerable to server-side request forgery in applications using WebSocket upgrades; CVE-2024-34351 \(high\): Next.js Server-Side Request Forgery in Server Actions; CVE-2024-46982 \(high\): Next.js Cache Poisoning; GHSA-h25m-26qc-wcjf \(high\): Next.js HTTP request deserialization can lead to DoS when using insecure React Server Components; CVE-2026-64641 \(high\): Next.js: Denial of Service in App Router using Server Actions; GHSA-mwv6-3258-q52c \(high\): Next Vulnerable to Denial of Service with Server Components; CVE-2026-94482 \(high\): Next.js: Denial of Service in App Router using Server Actions; CVE-2026-64645 \(high\): Next.js: Server-Side Request Forgery in rewrites via attacker-controlled destination hostname; GHSA-q4gf-8mx6-v5v3 \(high\): Next.js has a Denial of Service with Server Components; CVE-2026-27980 \(medium\): Next.js: Unbounded next/image disk cache growth can exhaust storage; CVE-2025-57822 \(medium\): Next.js Improper Middleware Redirect Handling Leads to SSRF; CVE-2026-64647 \(medium\): Next.js: Cache confusion of response bodies for requests with bodies containing invalid UTF-8 byte sequences; CVE-2026-64646 \(medium\): Next.js: Unbounded Server Action payload in Edge runtime; CVE-2026-64648 \(medium\): Next.js: Cache confusion of response bodies for requests with bodies; CVE-2024-56332 \(medium\): Next.js Allows a Denial of Service \(DoS\) with Server Actions; CVE-2026-64643 \(medium\): Next.js: Unauthenticated disclosure of internal Server Function endpoints; CVE-2025-59471 \(medium\): Next.js self-hosted applications vulnerable to DoS via Image Optimizer remotePatterns configuration; CVE-2026-44581 \(medium\): Next.js vulnerable to cross-site scripting in App Router applications using CSP nonces; CVE-2025-57752 \(medium\): Next.js Affected by Cache Key Confusion for Image Optimization API Routes; CVE-2024-47831 \(medium\): Denial of Service condition in Next.js image optimization; CVE-2026-29057 \(medium\): Next.js: HTTP request smuggling in rewrites; CVE-2026-44580 \(medium\): Next.js has cross-site scripting in beforeInteractive scripts with untrusted input; CVE-2026-44577 \(medium\): Next.js has a Denial of Service in the Image Optimization API; CVE-2026-119348 \(medium\): Next.js: Cross-client response injection and disclosure in self-hosted Next.js applications forwarding fetched responses; CVE-2025-55173 \(medium\): Next.js Content Injection Vulnerability for Image Optimization; CVE-2026-44572 \(low\): Next.js's Middleware / Proxy redirects can be cache-poisoned; CVE-2025-32421 \(low\): Next.js Race Condition to Cache Poisoning; CVE-2026-44582 \(low\): Next.js vulnerable to cache poisoning via collisions in React Server Component cache-busting

- `package.json:15`: jsonwebtoken@8.5.1 tem 3 falhas conhecidas: CVE-2022-23539 \(high\): jsonwebtoken unrestricted key type could lead to legacy keys usage; CVE-2022-23541 \(medium\): jsonwebtoken's insecure implementation of key retrieval function could lead to Forgeable Public/Private Tokens from RSA to HMAC; CVE-2022-23540 \(medium\): jsonwebtoken vulnerable to signature validation bypass due to insecure default algorithm in jwt.verify\(\)

  ```text
     14      "stripe": "14.10.0",
  >  15      "jsonwebtoken": "8.5.1"
     16    }
  ```

  A prova: Versão instalada 8.5.1 \(de package-lock.json\). Corrigido na 9.0.0: rode `npm install jsonwebtoken@9.0.0`.

  Por que isso é um achado?

  - A linha 15 tem `"jsonwebtoken": "8.5.1"`.
  - jsonwebtoken@8.5.1 tem 3 falhas conhecidas: CVE-2022-23539 \(high\): jsonwebtoken unrestricted key type could lead to legacy keys usage; CVE-2022-23541 \(medium\): jsonwebtoken's insecure implementation of key retrieval function could lead to Forgeable Public/Private Tokens from RSA to HMAC; CVE-2022-23540 \(medium\): jsonwebtoken vulnerable to signature validation bypass due to insecure default algorithm in jwt.verify\(\)


Saiba mais: <https://osv.dev>

### Chave service\_role do Supabase exposta · `LP-SEC-001`

**Crítica** · Segredos · 1 local · correção automática

**O que está errado.** A chave service\_role é a chave-mestra do seu projeto Supabase: ela ignora todas as políticas de RLS. Quem encontrá-la pode ler, alterar e apagar todos os dados de todos os seus usuários. Ela só pode ficar num servidor, nunca em código que vai para o git ou para o navegador.

**Como um invasor usaria.** Acha a chave no seu repositório ou no JavaScript do site e a usa na API do Supabase, que passa a ignorar todas as regras de RLS.

**Como corrigir.** 1\) No Supabase, vá em Project Settings \> API keys e gere uma nova chave service\_role / secret agora. 2\) Coloque a nova chave só numa variável de ambiente do servidor, ignorada pelo git \(SUPABASE\_SERVICE\_ROLE\_KEY, nunca com prefixo NEXT\_PUBLIC\_ ou VITE\_\). 3\) No navegador, use a chave anon/publishable junto com policies de RLS.

- `.env:4`

  ```text
      3  # needed by the admin page
  >   4  NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw
      5  
  ```

  Por que isso é um achado?

  - A linha 4 tem `eyJhbGciOi…lYWw`.
  - É um token assinado cujo papel \(role\) é `service_role`.
  - O nome da variável faz o framework enviá-la ao navegador.


Saiba mais: <https://supabase.com/docs/guides/api/api-keys>

### Segredo guardado numa variável de ambiente pública \(do navegador\) · `LP-SEC-009`

**Crítica** · Segredos · 4 locais · correção automática

**O que está errado.** Variáveis que começam com NEXT\_PUBLIC\_, VITE\_, REACT\_APP\_ ou EXPO\_PUBLIC\_ são copiadas para o JavaScript que todo visitante baixa. Colocar uma chave secreta ali publica a chave para a internet inteira, mesmo que o arquivo .env nunca vá para o git.

**Como um invasor usaria.** Abre o seu site, procura o valor da variável no JavaScript baixado e copia a chave. Não precisa invadir nada.

**Como corrigir.** Renomeie a variável sem o prefixo público \(o lockpick fix faz isso\), troque a chave porque ela já foi publicada e mova o código que a usa para o servidor \(route handler do Next.js, Edge Function do Supabase ou Firebase Function\). Depois gere o build e publique de novo.

- `.env:4`: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY é embutida no JavaScript enviado a todo navegador.

  ```text
      3  # needed by the admin page
  >   4  NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw
      5  
  ```

  Por que isso é um achado?

  - A linha 4 tem `NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw`.
  - NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY é embutida no JavaScript enviado a todo navegador.

- `app/api/admin/users/route.ts:6`: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY é embutida no JavaScript enviado a todo navegador.

  ```text
      5    process.env.NEXT_PUBLIC_SUPABASE_URL!,
  >   6    process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,
      7  );
  ```

  Por que isso é um achado?

  - A linha 6 tem `process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,`.
  - NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY é embutida no JavaScript enviado a todo navegador.

- `app/api/webhooks/stripe/route.ts:6`: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY é embutida no JavaScript enviado a todo navegador.

  ```text
      5    process.env.NEXT_PUBLIC_SUPABASE_URL!,
  >   6    process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,
      7  );
  ```

  Por que isso é um achado?

  - A linha 6 tem `process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,`.
  - NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY é embutida no JavaScript enviado a todo navegador.

- `app/dashboard/page.tsx:8`: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY é embutida no JavaScript enviado a todo navegador.

  ```text
      7    process.env.NEXT_PUBLIC_SUPABASE_URL!,
  >   8    process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,
      9  );
  ```

  Por que isso é um achado?

  - A linha 8 tem `process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,`.
  - NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY é embutida no JavaScript enviado a todo navegador.


Saiba mais: <https://nextjs.org/docs/app/guides/environment-variables#bundling-environment-variables-for-the-browser> · <https://vite.dev/guide/env-and-mode>

### Webhook da Stripe não confere a assinatura · `LP-STRIPE-001`

**Crítica** · Pagamentos · 1 local · correção automática

**O que está errado.** Este endpoint confia em qualquer JSON que recebe como evento da Stripe. Qualquer pessoa pode enviar um `checkout.session.completed` falso e ganhar o pedido, os créditos ou a assinatura sem pagar. A Stripe assina todo evento; o código precisa conferir essa assinatura antes de agir.

**Como um invasor usaria.** Envia um POST com um checkout.session.completed falso para a URL do seu webhook e recebe o pedido ou a assinatura de graça.

**Como corrigir.** Leia o corpo bruto \(`await req.text()`\), chame `stripe.webhooks.constructEvent(body, req.headers.get("stripe-signature"), process.env.STRIPE_WEBHOOK_SECRET)` e devolva 400 se der erro. O `lockpick fix` reescreve handlers do App Router para você.

- `app/api/webhooks/stripe/route.ts:9`

  ```text
      8  
  >   9  export async function POST(req: Request) {
     10    const event = await req.json();
  ```

  Por que isso é um achado?

  - A linha 9 tem `export async function POST`.
  - O mesmo arquivo tem `"checkout.session.completed"` \(linha 12\), que é o que faz a regra valer.
  - O mesmo arquivo tem `event.type ===` \(linha 12\), que é o que faz a regra valer.
  - Nenhuma das proteções que esta regra procura aparece no arquivo.


Saiba mais: <https://docs.stripe.com/webhooks#verify-official-libraries>

### Tabela do Supabase sem Row Level Security \(RLS\) · `LP-SUPA-001`

**Crítica** · Dados · 1 local · correção automática

**O que está errado.** O Supabase expõe toda tabela do schema `public` pela API REST. A chave anon que o seu frontend usa é pública de propósito; o RLS é a única coisa que decide quais linhas ela pode tocar. Com o RLS desligado, qualquer pessoa baixa, edita ou apaga a tabela inteira com uma requisição HTTP. Esta é a falha por trás da maioria dos vazamentos de apps Lovable/Supabase.

**Como um invasor usaria.** Copia a chave anon do JavaScript do seu site e pede /rest/v1/&lt;tabela\>?select=\*: a API devolve todas as linhas, e a mesma chave pode alterá-las ou apagá-las.

**Como corrigir.** Rode `alter table <tabela> enable row level security;` e crie policies que só deixam cada usuário acessar as próprias linhas, por exemplo `using ((select auth.uid()) = user_id)`. O `lockpick fix` escreve essa migração para você.

- `supabase/migrations/20240501120000_init.sql:11`: A tabela `public.orders` está com o Row Level Security desligado.

  ```text
     10  
  >  11  create table public.orders (
     12    id bigint generated always as identity primary key,
  ```

  A prova: Seu app envia a chave anon do Supabase ao navegador \(lib/supabase.ts:5\). Quem copiá-la pode ler e alterar todas as linhas: curl 'https://lkpkdemoexample00000.supabase.co/rest/v1/orders?select=\*' -H "apikey: &lt;anon key\>" Colunas expostas: id, user\_id, stripe\_session\_id, total\_cents, status, shipping\_address

  Por que isso é um achado?

  - A linha 11 tem `create table public.orders (`.
  - A tabela `public.orders` está com o Row Level Security desligado.


Saiba mais: <https://supabase.com/docs/guides/database/postgres/row-level-security> · <https://supabase.com/docs/guides/database/database-advisors?lint=0013_rls_disabled_in_public>

### Policy de RLS do Supabase que libera geral \(using true\) · `LP-SUPA-002`

**Crítica** · Dados · 2 locais

**O que está errado.** O RLS está ligado, mas a condição desta policy é só `true`, então ela vale para toda linha e todo mundo. Ferramentas de IA costumam escrevê-la para "fazer o erro sumir". Em escrita \(insert, update, delete\) qualquer pessoa altera ou apaga seus dados; em leitura, qualquer pessoa baixa a tabela inteira.

**Como um invasor usaria.** Usa a chave anon pública \(ou qualquer conta grátis\) para ler ou alterar linhas de outros usuários; a policy `true` deixa passar.

**Como corrigir.** Troque `true` por uma condição de verdade, normalmente de dono: `using ((select auth.uid()) = user_id)` e o mesmo no `with check`. Deixe `using (true)` só em SELECT de dados que são públicos de propósito.

- `supabase/migrations/20240501120000_init.sql:27`: A policy "Enable all access" em `notes` deixa qualquer pessoa na internet alterar ou apagar todas as linhas \(all using true\).

  ```text
     26  -- fix "new row violates row-level security policy"
  >  27  create policy "Enable all access" on public.notes
     28    for all using (true) with check (true);
  ```

  Por que isso é um achado?

  - A linha 27 tem `create policy "Enable all access" on public.notes`.
  - A policy "Enable all access" em `notes` deixa qualquer pessoa na internet alterar ou apagar todas as linhas \(all using true\).

- `supabase/migrations/20240501120000_init.sql:8`: A policy "Profiles are viewable by everyone" em `profiles` deixa qualquer pessoa na internet ler todas as linhas \(select using true\).

  ```text
      7  alter table public.profiles enable row level security;
  >   8  create policy "Profiles are viewable by everyone" on public.profiles
      9    for select using (true);
  ```

  A prova: Só é aceitável se a tabela guarda dados públicos \(ex.: catálogo de produtos\). Caso contrário, restrinja ao dono da linha.

  Por que isso é um achado?

  - A linha 8 tem `create policy "Profiles are viewable by everyone" on public.…`.
  - A policy "Profiles are viewable by everyone" em `profiles` deixa qualquer pessoa na internet ler todas as linhas \(select using true\).


Saiba mais: <https://supabase.com/docs/guides/database/postgres/row-level-security#policies>

### Código de navegador usa a service\_role / API admin do Supabase · `LP-SUPA-003`

**Crítica** · Dados · 1 local

**O que está errado.** Este arquivo roda no navegador do visitante, mas cria um cliente Supabase com a chave service\_role ou chama `auth.admin`. Tudo o que este código faz, qualquer visitante também faz: a chave vai junto com a página e ignora todas as policies de RLS.

**Como um invasor usaria.** Abre o DevTools, pega a chave service\_role da página e a usa para ler e alterar tudo, como admin.

**Como corrigir.** Use a chave anon/publishable no navegador e proteja os dados com RLS. Mova as operações de administrador para uma rota de servidor ou Edge Function do Supabase que confere o usuário antes, e troque a chave service\_role.

- `app/dashboard/page.tsx:8`

  ```text
      7    process.env.NEXT_PUBLIC_SUPABASE_URL!,
  >   8    process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,
      9  );
  ```

  Por que isso é um achado?

  - A linha 8 tem `SERVICE_ROLE`.
  - Este código é enviado ao navegador de todo visitante, onde qualquer pessoa pode lê-lo.


Saiba mais: <https://supabase.com/docs/guides/api/api-keys#the-servicerole-key>

### Rota de API mexe em dados sem conferir quem está chamando · `LP-API-001`

**Alta** · Rotas e acesso · 1 local

**O que está errado.** Esta rota de API lê ou grava dados \(banco, cliente admin do Supabase, Stripe...\) mas nada nela confere se quem chama está logado. Rotas de API são URLs públicas: qualquer pessoa as chama direto com curl, fora das telas e botões do seu app.

**Como um invasor usaria.** Abre o DevTools, copia a URL da rota na aba Rede e a chama com curl, sem fazer login, trocando os ids na requisição para ler ou alterar dados de outras pessoas.

**Como corrigir.** No começo de cada handler, pegue o usuário atual \(por exemplo `const { data: { user } } = await supabase.auth.getUser()`, `await auth()` ou `getServerSession()`\) e devolva 401 se não houver. Depois confira se ele pode acessar aquele registro. Se a rota é pública de propósito, coloque `// lockpick-ignore LP-API-001` acima dela.

- `app/api/admin/users/route.ts:9`: O handler GET nunca confere o usuário logado.

  ```text
      8  
  >   9  export async function GET() {
     10    const { data } = await admin.from("profiles").select("*, orders(*)");
  ```

  Por que isso é um achado?

  - A linha 9 tem `GET`.
  - O mesmo arquivo tem `createClient(` \(linha 4\), que é o que faz a regra valer.
  - Nenhuma das proteções que esta regra procura aparece no arquivo.


Saiba mais: <https://nextjs.org/docs/app/guides/authentication> · <https://owasp.org/API-Security/editions/2023/en/0xa1-broken-object-level-authorization/>

### Server Action grava dados sem validar a entrada · `LP-API-002`

**Alta** · Rotas e acesso · 1 local

**O que está errado.** Toda função exportada num arquivo "use server" vira um endpoint público que qualquer pessoa pode chamar com quaisquer argumentos, não só o seu formulário. Este arquivo grava no banco sem validar o que recebe \(e, no pior caso, sem conferir quem chama\), então atacantes alteram registros de outros usuários ou injetam campos inesperados.

**Como um invasor usaria.** Encontra o id da action no JavaScript da página e envia argumentos montados à mão \(o id de outro usuário, um preço negativo, um texto gigante\) que o seu formulário nunca enviaria.

**Como corrigir.** Em cada action, primeiro pegue o usuário atual e recuse chamadas anônimas, depois valide a entrada com um schema \(ex.: `const data = Schema.parse(input)` com zod\) e grave só os campos esperados, sempre restritos àquele usuário.

- `app/actions.ts:5`: As actions deste arquivo \(a começar por updateOrderAddress\) não conferem o usuário nem validam a entrada.

  ```text
      4  
  >   5  export async function updateOrderAddress(orderId: number, address: string) {
      6    await supabase.from("orders").update({ shipping_address: address }).eq("id", orderId);
  ```

  Por que isso é um achado?

  - A linha 5 tem `updateOrderAddress`.
  - O mesmo arquivo tem `.update(` \(linha 6\), que é o que faz a regra valer.
  - Nenhuma das proteções que esta regra procura aparece no arquivo.


Saiba mais: <https://nextjs.org/docs/app/guides/data-security#server-actions>

### Segredo de JWT / sessão escrito no código · `LP-SEC-008`

**Alta** · Segredos · 1 local

**O que está errado.** Este segredo assina seus tokens de login ou cookies de sessão. Quem o lê \(no git, num zip vazado, num print\) consegue assinar o próprio token e entrar como qualquer usuário, inclusive administradores.

**Como um invasor usaria.** Usa o segredo para assinar um token de sessão próprio dizendo "sou o admin", e o seu servidor confia.

**Como corrigir.** Gere um segredo longo e aleatório \(`openssl rand -base64 32`\), guarde-o numa variável de ambiente só do servidor \(JWT\_SECRET / AUTH\_SECRET\) e leia com process.env. Trocar o segredo desloga todo mundo, que é o desejado.

- `lib/auth.ts:4`: O segredo de assinatura é o texto fixo "my-super-secret-jwt-key-2024".

  ```text
      3  export function createSession(userId: string) {
  >   4    return jwt.sign({ sub: userId }, "my-super-secret-jwt-key-2024", { expiresIn: "7d" });
      5  }
  ```

  Por que isso é um achado?

  - A linha 4 tem `"my-super-secret-jwt-key-2024"`.


Saiba mais: <https://cheatsheetseries.owasp.org/cheatsheets/JSON_Web_Token_for_Java_Cheat_Sheet.html>

### Arquivo .env com segredos vai para o git · `LP-SEC-010`

**Alta** · Segredos · 1 local

**O que está errado.** Este arquivo .env guarda segredos e não está no .gitignore, então vai para o repositório junto com o código. Quem tiver acesso ao repositório \(ou a um fork público, um zip exportado, um notebook perdido\) leva todas as chaves. Apagar o arquivo depois não o remove do histórico do git.

**Como um invasor usaria.** Consegue acesso ao repositório \(um fork público, um ex-colaborador, um zip vazado\) e lê todas as chaves do arquivo ou do histórico do git.

**Como corrigir.** Adicione `.env*` \(e `!.env.example`\) ao .gitignore, rode `git rm --cached <arquivo>`, troque todas as chaves listadas e mantenha um .env.example com valores vazios para documentar o que é preciso.

- `.env:4`: `.env` vai para o git com: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY.

  ```text
      3  # needed by the admin page
  >   4  NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw
      5  
  ```

  Por que isso é um achado?

  - A linha 4 tem `NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw`.
  - `.env` vai para o git com: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY.


Saiba mais: <https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/removing-sensitive-data-from-a-repository>

### View do Supabase ignora o Row Level Security · `LP-SUPA-004`

**Alta** · Dados · 1 local

**O que está errado.** Views do Postgres rodam com as permissões de quem as criou, não de quem consulta. Uma view no schema `public` pode ser lida pela API do Supabase, então ela entrega linhas de tabelas que o RLS deveria proteger.

**Como um invasor usaria.** Pede a view por /rest/v1/&lt;view\> com a chave anon e recebe linhas que o RLS esconde nas tabelas originais.

**Como corrigir.** Recrie a view com `with (security_invoker = true)` \(Postgres 15+\), ou rode `alter view <nome> set (security_invoker = true);`, ou mova-a para um schema que não é exposto. Views materializadas não usam RLS: tire o acesso com `revoke select on <nome> from anon, authenticated;`.

- `supabase/migrations/20240501120000_init.sql:30`: A view `public.order_totals` roda com os direitos do dono e ignora o RLS das tabelas que lê.

  ```text
     29  
  >  30  create view public.order_totals as
     31    select user_id, sum(total_cents) as total from public.orders group by user_id;
  ```

  Por que isso é um achado?

  - A linha 30 tem `create view public.order_totals as`.
  - A view `public.order_totals` roda com os direitos do dono e ignora o RLS das tabelas que lê.


Saiba mais: <https://supabase.com/docs/guides/database/database-advisors?lint=0010_security_definer_view>

### Chave secreta da Stripe exposta · `LP-SEC-002`

**Média** · Segredos · 1 local · correção automática

**O que está errado.** Uma chave secreta da Stripe \(sk\_live\_ / rk\_live\_\) pode criar cobranças, fazer estornos para qualquer cartão e ler seus clientes e repasses. Se ela está no código ou no site, atacantes podem tirar dinheiro da sua conta. Chaves de teste \(sk\_test\_\) não movem dinheiro real, mas expõem os dados de teste.

**Como um invasor usaria.** Copia a chave e chama a API da Stripe direto: lista seus clientes, faz reembolsos para o próprio cartão ou lê seus repasses.

**Como corrigir.** Gere uma nova chave no painel da Stripe \(Developers \> API keys\), guarde-a numa variável de ambiente só do servidor \(STRIPE\_SECRET\_KEY\) e chame a Stripe apenas no servidor. O navegador só precisa da chave publicável \(pk\_\).

- `lib/stripe.ts:3`

  ```text
      2  
  >   3  export const stripe = new Stripe("sk_test_51…nly9");
      4  
  ```

  Por que isso é um achado?

  - A linha 3 tem `sk_test_51…nly9`.


Saiba mais: <https://docs.stripe.com/keys>

### Cabeçalhos de segurança do navegador não configurados · `LP-CFG-001`

**Baixa** · Configuração · 1 local

**O que está errado.** Cabeçalhos de segurança mandam o navegador bloquear ataques comuns: o Content-Security-Policy limita quais scripts podem rodar \(reduz o estrago de um XSS\), o X-Frame-Options impede outros sites de embutir o seu para enganar cliques e o X-Content-Type-Options evita confusão de tipo de arquivo.

**Como um invasor usaria.** Aproveita outra falha, como um XSS ou sua página carregada num frame invisível no site dele, e nada no navegador impede.

**Como corrigir.** Adicione onde a sua hospedagem lê cabeçalhos: `headers()` no next.config, `"headers"` no vercel.json ou firebase.json, ou um arquivo `_headers` na Netlify. Comece com `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff` e um Content-Security-Policy.

- `next.config.js:1`: Cabeçalhos ausentes: Content-Security-Policy, X-Frame-Options, X-Content-Type-Options.

  ```text
  >   1  /** @type {import('next').NextConfig} */
      2  const nextConfig = {
  ```

  Por que isso é um achado?

  - A linha 1 tem `/** @type {import('next').NextConfig} */`.
  - Cabeçalhos ausentes: Content-Security-Policy, X-Frame-Options, X-Content-Type-Options.


Saiba mais: <https://nextjs.org/docs/app/api-reference/config/next-config-js/headers> · <https://owasp.org/www-project-secure-headers/>

### Source maps publicados em produção · `LP-CFG-003`

**Baixa** · Configuração · 1 local

**O que está errado.** Source maps reconstroem o seu código original e legível no DevTools do navegador, com comentários, rotas internas de API e regras de negócio. Isso facilita muito achar a próxima falha.

**Como um invasor usaria.** Abre DevTools \> Fontes e lê o seu código original, com comentários, procurando rotas escondidas, checagens de admin e chaves.

**Como corrigir.** Desligue em produção \(`productionBrowserSourceMaps: false` no next.config, `build.sourcemap: false` ou `"hidden"` no vite.config\) e envie os maps de forma privada para a ferramenta de erros, se precisar.

- `next.config.js:5`

  ```text
      4    // easier debugging in production
  >   5    productionBrowserSourceMaps: true,
      6  };
  ```

  Por que isso é um achado?

  - A linha 5 tem `productionBrowserSourceMaps: true`.


Saiba mais: <https://nextjs.org/docs/app/api-reference/config/next-config-js/productionBrowserSourceMaps> · <https://vite.dev/config/build-options#build-sourcemap>

## Detalhes técnicos

- Ferramenta: `lockpick 0.3.1`
- Conjunto de regras: `b958671f20c0aa9b`
- Formato: `lockpick.report.v1`
- Data: `2026-12-09`
- Pasta: `examples/next-supabase-vulnerable`
- Marcadores de projeto: `package.json`
- Arquivos varridos: 15
- Regras rodadas: 34
- Arquivos SQL: 1
- Tabelas: 3
- Pacotes: 6
- Base de alertas \(OSV\): 5 de dezembro de 2026 \(embutida, pacotes mais usados\)
- Tempo de varredura: 134 ms
