# next-supabase-vulnerable

Security report · December 9, 2026 · Lockpick 0.3.1

## Summary

**Overall score: F · 36/100**

> This app has flaws that expose data, keys or money right now. Fix the critical items before you share the app with anyone.

- We found 16 different problems, in 21 places in the code.
- 11 are critical: someone can exploit them today, without special skills.
- 8 of those places have an automatic fix in Lockpick; the others come with step-by-step instructions.

| Critical | High | Medium | Low |
|---:|---:|---:|---:|
| 11 | 6 | 2 | 2 |

## Score by category

| | score | | |
|---|---:|:---:|---|
| Data | 20 | F | 5 · critical |
| Secrets | 16 | F | 8 · critical |
| Routes and auth | 46 | D | 2 · high |
| Payments | 40 | D | 1 · critical |
| Dependencies | 31 | F | 2 · critical |
| Config | 38 | F | 3 · critical |
| AI cost | 100 | A+ | No findings. |

## Findings

### .env or .git published with the website · `LP-CFG-002`

**Critical** · Config · 1 location

**What is wrong.** Files inside public/, static/ or the build output are served to anyone who asks for them. A `.env` there hands out your keys at https://your-site/.env; a `.git` folder lets attackers download your whole source code and history. Bots request these paths on every site.

**How an attacker would use it.** Runs a bot that requests /.env and /.git/config on every site it finds. Yours answers with the file: keys first, then the whole source code.

**How to fix.** Delete the file or folder from the served directory, make sure your static server denies dotfiles, redeploy, and rotate any key that was in it.

- `public/.env.production:1`: `public/.env.production` is published with your site.

  ```text
  >   1  NEXT_PUBLIC_SITE_URL=https://demo-shop.example.com
      2  
  ```

  The proof: Anyone can download it: curl https://&lt;your-site\>/.env.production

  Why is this a finding?

  - Line 1 has `NEXT_PUBLIC_SITE_URL=https://demo-shop.example.com`.
  - `public/.env.production` is published with your site.


Learn more: <https://owasp.org/www-project-web-security-testing-guide/latest/4-Web_Application_Security_Testing/02-Configuration_and_Deployment_Management_Testing/04-Review_Old_Backup_and_Unreferenced_Files_for_Sensitive_Information>

### Dependency with a known vulnerability · `LP-DEP-001`

**Critical** · Dependencies · 2 locations

**What is wrong.** A package installed in this project has a publicly known vulnerability \(CVE / GitHub advisory\). Attackers scan the internet for apps running vulnerable versions, especially of frameworks like Next.js, because the exploit is already written.

**How an attacker would use it.** Looks up the version your site runs, downloads the public exploit for that advisory and points it at your site.

**How to fix.** Upgrade to the fixed version shown \(`npm install <package>@<version>`, or the pnpm/yarn/bun equivalent\), run your tests, and redeploy. Lockpick checks an offline snapshot of advisories; pass `--osv-db <folder>` with an OSV export for full coverage.

- `package.json:10`: next@14.1.0 has 36 known vulnerabilities: GHSA-2464-fhr4-w9xw \(critical\): Next.js: Unauthenticated Remote Code Execution in Image Optimization API when SVG files are used; GHSA-2xp9-vwfh-vxw4 \(critical\): Next.js: Unauthenticated Remote Code Execution in Image Optimization API when AVIF files are used; CVE-2025-29927 \(critical\): Authorization Bypass in Next.js Middleware; CVE-2026-75604 \(critical\): Next.js: Unauthenticated Remote Code Execution on windows-hosted servers; CVE-2026-44573 \(high\): Next.js has a Middleware / Proxy bypass in Pages Router applications using i18n; GHSA-5j59-xgg2-r9c4 \(high\): Next has a Denial of Service with Server Components - Incomplete Fix Follow-Up; CVE-2024-51479 \(high\): Next.js authorization bypass vulnerability; GHSA-8h8q-6873-q5fj \(high\): Next.js Vulnerable to Denial of Service with Server Components; CVE-2026-44578 \(high\): Next.js vulnerable to server-side request forgery in applications using WebSocket upgrades; CVE-2024-34351 \(high\): Next.js Server-Side Request Forgery in Server Actions; CVE-2024-46982 \(high\): Next.js Cache Poisoning; GHSA-h25m-26qc-wcjf \(high\): Next.js HTTP request deserialization can lead to DoS when using insecure React Server Components; CVE-2026-64641 \(high\): Next.js: Denial of Service in App Router using Server Actions; GHSA-mwv6-3258-q52c \(high\): Next Vulnerable to Denial of Service with Server Components; CVE-2026-94482 \(high\): Next.js: Denial of Service in App Router using Server Actions; CVE-2026-64645 \(high\): Next.js: Server-Side Request Forgery in rewrites via attacker-controlled destination hostname; GHSA-q4gf-8mx6-v5v3 \(high\): Next.js has a Denial of Service with Server Components; CVE-2026-27980 \(medium\): Next.js: Unbounded next/image disk cache growth can exhaust storage; CVE-2025-57822 \(medium\): Next.js Improper Middleware Redirect Handling Leads to SSRF; CVE-2026-64647 \(medium\): Next.js: Cache confusion of response bodies for requests with bodies containing invalid UTF-8 byte sequences; CVE-2026-64646 \(medium\): Next.js: Unbounded Server Action payload in Edge runtime; CVE-2026-64648 \(medium\): Next.js: Cache confusion of response bodies for requests with bodies; CVE-2024-56332 \(medium\): Next.js Allows a Denial of Service \(DoS\) with Server Actions; CVE-2026-64643 \(medium\): Next.js: Unauthenticated disclosure of internal Server Function endpoints; CVE-2025-59471 \(medium\): Next.js self-hosted applications vulnerable to DoS via Image Optimizer remotePatterns configuration; CVE-2026-44581 \(medium\): Next.js vulnerable to cross-site scripting in App Router applications using CSP nonces; CVE-2025-57752 \(medium\): Next.js Affected by Cache Key Confusion for Image Optimization API Routes; CVE-2024-47831 \(medium\): Denial of Service condition in Next.js image optimization; CVE-2026-29057 \(medium\): Next.js: HTTP request smuggling in rewrites; CVE-2026-44580 \(medium\): Next.js has cross-site scripting in beforeInteractive scripts with untrusted input; CVE-2026-44577 \(medium\): Next.js has a Denial of Service in the Image Optimization API; CVE-2026-119348 \(medium\): Next.js: Cross-client response injection and disclosure in self-hosted Next.js applications forwarding fetched responses; CVE-2025-55173 \(medium\): Next.js Content Injection Vulnerability for Image Optimization; CVE-2026-44572 \(low\): Next.js's Middleware / Proxy redirects can be cache-poisoned; CVE-2025-32421 \(low\): Next.js Race Condition to Cache Poisoning; CVE-2026-44582 \(low\): Next.js vulnerable to cache poisoning via collisions in React Server Component cache-busting

  ```text
      9    "dependencies": {
  >  10      "next": "14.1.0",
     11      "react": "18.2.0",
  ```

  The proof: Installed version 14.1.0 \(from package-lock.json\). Fixed in 15.5.29: run `npm install next@15.5.29`.

  Why is this a finding?

  - Line 10 has `"next": "14.1.0",`.
  - next@14.1.0 has 36 known vulnerabilities: GHSA-2464-fhr4-w9xw \(critical\): Next.js: Unauthenticated Remote Code Execution in Image Optimization API when SVG files are used; GHSA-2xp9-vwfh-vxw4 \(critical\): Next.js: Unauthenticated Remote Code Execution in Image Optimization API when AVIF files are used; CVE-2025-29927 \(critical\): Authorization Bypass in Next.js Middleware; CVE-2026-75604 \(critical\): Next.js: Unauthenticated Remote Code Execution on windows-hosted servers; CVE-2026-44573 \(high\): Next.js has a Middleware / Proxy bypass in Pages Router applications using i18n; GHSA-5j59-xgg2-r9c4 \(high\): Next has a Denial of Service with Server Components - Incomplete Fix Follow-Up; CVE-2024-51479 \(high\): Next.js authorization bypass vulnerability; GHSA-8h8q-6873-q5fj \(high\): Next.js Vulnerable to Denial of Service with Server Components; CVE-2026-44578 \(high\): Next.js vulnerable to server-side request forgery in applications using WebSocket upgrades; CVE-2024-34351 \(high\): Next.js Server-Side Request Forgery in Server Actions; CVE-2024-46982 \(high\): Next.js Cache Poisoning; GHSA-h25m-26qc-wcjf \(high\): Next.js HTTP request deserialization can lead to DoS when using insecure React Server Components; CVE-2026-64641 \(high\): Next.js: Denial of Service in App Router using Server Actions; GHSA-mwv6-3258-q52c \(high\): Next Vulnerable to Denial of Service with Server Components; CVE-2026-94482 \(high\): Next.js: Denial of Service in App Router using Server Actions; CVE-2026-64645 \(high\): Next.js: Server-Side Request Forgery in rewrites via attacker-controlled destination hostname; GHSA-q4gf-8mx6-v5v3 \(high\): Next.js has a Denial of Service with Server Components; CVE-2026-27980 \(medium\): Next.js: Unbounded next/image disk cache growth can exhaust storage; CVE-2025-57822 \(medium\): Next.js Improper Middleware Redirect Handling Leads to SSRF; CVE-2026-64647 \(medium\): Next.js: Cache confusion of response bodies for requests with bodies containing invalid UTF-8 byte sequences; CVE-2026-64646 \(medium\): Next.js: Unbounded Server Action payload in Edge runtime; CVE-2026-64648 \(medium\): Next.js: Cache confusion of response bodies for requests with bodies; CVE-2024-56332 \(medium\): Next.js Allows a Denial of Service \(DoS\) with Server Actions; CVE-2026-64643 \(medium\): Next.js: Unauthenticated disclosure of internal Server Function endpoints; CVE-2025-59471 \(medium\): Next.js self-hosted applications vulnerable to DoS via Image Optimizer remotePatterns configuration; CVE-2026-44581 \(medium\): Next.js vulnerable to cross-site scripting in App Router applications using CSP nonces; CVE-2025-57752 \(medium\): Next.js Affected by Cache Key Confusion for Image Optimization API Routes; CVE-2024-47831 \(medium\): Denial of Service condition in Next.js image optimization; CVE-2026-29057 \(medium\): Next.js: HTTP request smuggling in rewrites; CVE-2026-44580 \(medium\): Next.js has cross-site scripting in beforeInteractive scripts with untrusted input; CVE-2026-44577 \(medium\): Next.js has a Denial of Service in the Image Optimization API; CVE-2026-119348 \(medium\): Next.js: Cross-client response injection and disclosure in self-hosted Next.js applications forwarding fetched responses; CVE-2025-55173 \(medium\): Next.js Content Injection Vulnerability for Image Optimization; CVE-2026-44572 \(low\): Next.js's Middleware / Proxy redirects can be cache-poisoned; CVE-2025-32421 \(low\): Next.js Race Condition to Cache Poisoning; CVE-2026-44582 \(low\): Next.js vulnerable to cache poisoning via collisions in React Server Component cache-busting

- `package.json:15`: jsonwebtoken@8.5.1 has 3 known vulnerabilities: CVE-2022-23539 \(high\): jsonwebtoken unrestricted key type could lead to legacy keys usage; CVE-2022-23541 \(medium\): jsonwebtoken's insecure implementation of key retrieval function could lead to Forgeable Public/Private Tokens from RSA to HMAC; CVE-2022-23540 \(medium\): jsonwebtoken vulnerable to signature validation bypass due to insecure default algorithm in jwt.verify\(\)

  ```text
     14      "stripe": "14.10.0",
  >  15      "jsonwebtoken": "8.5.1"
     16    }
  ```

  The proof: Installed version 8.5.1 \(from package-lock.json\). Fixed in 9.0.0: run `npm install jsonwebtoken@9.0.0`.

  Why is this a finding?

  - Line 15 has `"jsonwebtoken": "8.5.1"`.
  - jsonwebtoken@8.5.1 has 3 known vulnerabilities: CVE-2022-23539 \(high\): jsonwebtoken unrestricted key type could lead to legacy keys usage; CVE-2022-23541 \(medium\): jsonwebtoken's insecure implementation of key retrieval function could lead to Forgeable Public/Private Tokens from RSA to HMAC; CVE-2022-23540 \(medium\): jsonwebtoken vulnerable to signature validation bypass due to insecure default algorithm in jwt.verify\(\)


Learn more: <https://osv.dev>

### Supabase service\_role key exposed · `LP-SEC-001`

**Critical** · Secrets · 1 location · automatic fix

**What is wrong.** The service\_role key is the master key of your Supabase project: it skips every Row Level Security policy. Anyone who finds it can read, change and delete all data of all your users. It must only live on a server, never in code that is committed or sent to the browser.

**How an attacker would use it.** Finds the key in your repository or in the site's JavaScript and uses it with the Supabase API, which then ignores every RLS rule.

**How to fix.** 1\) In Supabase, go to Project Settings \> API keys and roll \(rotate\) the service\_role / secret key now. 2\) Put the new key only in a server-side, git-ignored environment variable \(SUPABASE\_SERVICE\_ROLE\_KEY, never with a NEXT\_PUBLIC\_ or VITE\_ prefix\). 3\) In the browser, use the anon/publishable key plus RLS policies.

- `.env:4`

  ```text
      3  # needed by the admin page
  >   4  NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw
      5  
  ```

  Why is this a finding?

  - Line 4 has `eyJhbGciOi…lYWw`.
  - It is a signed token whose role is `service_role`.
  - The variable name makes the framework ship it to the browser.


Learn more: <https://supabase.com/docs/guides/api/api-keys>

### Secret stored in a public \(browser\) environment variable · `LP-SEC-009`

**Critical** · Secrets · 4 locations · automatic fix

**What is wrong.** Variables starting with NEXT\_PUBLIC\_, VITE\_, REACT\_APP\_ or EXPO\_PUBLIC\_ are copied into the JavaScript that every visitor downloads. Putting a secret key there publishes it to the whole internet, even if the .env file itself is never committed.

**How an attacker would use it.** Opens your site, searches the downloaded JavaScript for the variable's value and copies the key. No hacking needed.

**How to fix.** Rename the variable without the public prefix \(lockpick fix does it\), rotate the key because it was already published, and move the code that uses it to the server \(a Next.js route handler, a Supabase Edge Function or a Firebase Function\). Then rebuild and redeploy.

- `.env:4`: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY is inlined into the JavaScript sent to every browser.

  ```text
      3  # needed by the admin page
  >   4  NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw
      5  
  ```

  Why is this a finding?

  - Line 4 has `NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw`.
  - NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY is inlined into the JavaScript sent to every browser.

- `app/api/admin/users/route.ts:6`: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY is inlined into the JavaScript sent to every browser.

  ```text
      5    process.env.NEXT_PUBLIC_SUPABASE_URL!,
  >   6    process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,
      7  );
  ```

  Why is this a finding?

  - Line 6 has `process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,`.
  - NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY is inlined into the JavaScript sent to every browser.

- `app/api/webhooks/stripe/route.ts:6`: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY is inlined into the JavaScript sent to every browser.

  ```text
      5    process.env.NEXT_PUBLIC_SUPABASE_URL!,
  >   6    process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,
      7  );
  ```

  Why is this a finding?

  - Line 6 has `process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,`.
  - NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY is inlined into the JavaScript sent to every browser.

- `app/dashboard/page.tsx:8`: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY is inlined into the JavaScript sent to every browser.

  ```text
      7    process.env.NEXT_PUBLIC_SUPABASE_URL!,
  >   8    process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,
      9  );
  ```

  Why is this a finding?

  - Line 8 has `process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,`.
  - NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY is inlined into the JavaScript sent to every browser.


Learn more: <https://nextjs.org/docs/app/guides/environment-variables#bundling-environment-variables-for-the-browser> · <https://vite.dev/guide/env-and-mode>

### Stripe webhook does not verify the signature · `LP-STRIPE-001`

**Critical** · Payments · 1 location · automatic fix

**What is wrong.** This endpoint trusts whatever JSON it receives as a Stripe event. Anyone can POST a fake `checkout.session.completed` to it and get the order, credits or subscription without paying. Stripe signs every event; the code must check that signature before acting.

**How an attacker would use it.** Sends a POST with a fake checkout.session.completed to your webhook URL and receives the order or the subscription for free.

**How to fix.** Read the raw body \(`await req.text()`\), then call `stripe.webhooks.constructEvent(body, req.headers.get("stripe-signature"), process.env.STRIPE_WEBHOOK_SECRET)` and return 400 if it throws. `lockpick fix` rewrites App Router handlers for you.

- `app/api/webhooks/stripe/route.ts:9`

  ```text
      8  
  >   9  export async function POST(req: Request) {
     10    const event = await req.json();
  ```

  Why is this a finding?

  - Line 9 has `export async function POST`.
  - The same file has `"checkout.session.completed"` \(line 12\), which this rule needs to apply.
  - The same file has `event.type ===` \(line 12\), which this rule needs to apply.
  - None of the safeguards this rule looks for appear anywhere in the file.


Learn more: <https://docs.stripe.com/webhooks#verify-official-libraries>

### Supabase table without Row Level Security · `LP-SUPA-001`

**Critical** · Data · 1 location · automatic fix

**What is wrong.** Supabase exposes every table in the `public` schema through its REST API. The anon key that your frontend uses is public on purpose; RLS is the only thing deciding which rows it may touch. With RLS off, anyone can download, edit or delete the whole table with one HTTP request. This is the hole behind most Lovable/Supabase data leaks.

**How an attacker would use it.** Copies the anon key from your site's JavaScript and requests /rest/v1/&lt;table\>?select=\*: the API returns every row, and the same key can edit or delete them.

**How to fix.** Run `alter table <table> enable row level security;` and add policies that only let users reach their own rows, e.g. `using ((select auth.uid()) = user_id)`. `lockpick fix` writes this migration for you.

- `supabase/migrations/20240501120000_init.sql:11`: Table `public.orders` has Row Level Security turned off.

  ```text
     10  
  >  11  create table public.orders (
     12    id bigint generated always as identity primary key,
  ```

  The proof: Your app ships the Supabase anon key to browsers \(lib/supabase.ts:5\). Anyone who copies it can read and change every row: curl 'https://lkpkdemoexample00000.supabase.co/rest/v1/orders?select=\*' -H "apikey: &lt;anon key\>" Columns exposed: id, user\_id, stripe\_session\_id, total\_cents, status, shipping\_address

  Why is this a finding?

  - Line 11 has `create table public.orders (`.
  - Table `public.orders` has Row Level Security turned off.


Learn more: <https://supabase.com/docs/guides/database/postgres/row-level-security> · <https://supabase.com/docs/guides/database/database-advisors?lint=0013_rls_disabled_in_public>

### Supabase RLS policy that allows everyone \(using true\) · `LP-SUPA-002`

**Critical** · Data · 2 locations

**What is wrong.** RLS is on, but this policy's condition is simply `true`, so it matches every row for every caller. AI tools often write it to "make the error go away". For writes \(insert, update, delete\) it means anyone can change or wipe your data; for reads, anyone can download the whole table.

**How an attacker would use it.** Uses the public anon key \(or any free account\) to read or change rows that belong to other users; the `true` policy lets it through.

**How to fix.** Replace `true` with a real condition, usually ownership: `using ((select auth.uid()) = user_id)` and the same in `with check`. Keep `using (true)` only for SELECT on data that is meant to be public.

- `supabase/migrations/20240501120000_init.sql:27`: Policy "Enable all access" on `notes` lets anyone on the internet change or delete every row \(all using true\).

  ```text
     26  -- fix "new row violates row-level security policy"
  >  27  create policy "Enable all access" on public.notes
     28    for all using (true) with check (true);
  ```

  Why is this a finding?

  - Line 27 has `create policy "Enable all access" on public.notes`.
  - Policy "Enable all access" on `notes` lets anyone on the internet change or delete every row \(all using true\).

- `supabase/migrations/20240501120000_init.sql:8`: Policy "Profiles are viewable by everyone" on `profiles` lets anyone on the internet read every row \(select using true\).

  ```text
      7  alter table public.profiles enable row level security;
  >   8  create policy "Profiles are viewable by everyone" on public.profiles
      9    for select using (true);
  ```

  The proof: Fine only if this table holds public data \(e.g. a product catalog\). Otherwise, scope it to the row owner.

  Why is this a finding?

  - Line 8 has `create policy "Profiles are viewable by everyone" on public.…`.
  - Policy "Profiles are viewable by everyone" on `profiles` lets anyone on the internet read every row \(select using true\).


Learn more: <https://supabase.com/docs/guides/database/postgres/row-level-security#policies>

### Browser code uses the Supabase service\_role / admin API · `LP-SUPA-003`

**Critical** · Data · 1 location

**What is wrong.** This file runs in the visitor's browser but creates a Supabase client with the service\_role key or calls `auth.admin`. Whatever this code can do, any visitor can do too: the key ships with the page and bypasses all RLS policies.

**How an attacker would use it.** Opens DevTools, takes the service\_role key from the page and uses it to read and change everything, as an admin.

**How to fix.** Use the anon/publishable key in the browser and protect data with RLS. Move admin operations to a server route or Supabase Edge Function that checks the user first, and rotate the service\_role key.

- `app/dashboard/page.tsx:8`

  ```text
      7    process.env.NEXT_PUBLIC_SUPABASE_URL!,
  >   8    process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,
      9  );
  ```

  Why is this a finding?

  - Line 8 has `SERVICE_ROLE`.
  - This code is shipped to every visitor's browser, where anyone can read it.


Learn more: <https://supabase.com/docs/guides/api/api-keys#the-servicerole-key>

### API route touches data without checking who is calling · `LP-API-001`

**High** · Routes and auth · 1 location

**What is wrong.** This API route reads or writes data \(database, Supabase admin client, Stripe...\) but nothing in it checks that the caller is logged in. API routes are public URLs: anyone can call them directly with curl, outside your app's screens and buttons.

**How an attacker would use it.** Opens DevTools, copies the route's URL from the Network tab, then calls it with curl, without logging in, changing ids in the request to read or edit other people's data.

**How to fix.** At the top of each handler, get the current user \(e.g. `const { data: { user } } = await supabase.auth.getUser()`, `await auth()` or `getServerSession()`\) and return 401 if there is none. Then check that the user may access the specific record. If the route is public on purpose, add `// lockpick-ignore LP-API-001` above it.

- `app/api/admin/users/route.ts:9`: The GET handler never checks the logged-in user.

  ```text
      8  
  >   9  export async function GET() {
     10    const { data } = await admin.from("profiles").select("*, orders(*)");
  ```

  Why is this a finding?

  - Line 9 has `GET`.
  - The same file has `createClient(` \(line 4\), which this rule needs to apply.
  - None of the safeguards this rule looks for appear anywhere in the file.


Learn more: <https://nextjs.org/docs/app/guides/authentication> · <https://owasp.org/API-Security/editions/2023/en/0xa1-broken-object-level-authorization/>

### Server Action writes data without validating input · `LP-API-002`

**High** · Routes and auth · 1 location

**What is wrong.** Every exported function in a "use server" file becomes a public endpoint that anyone can call with any arguments, not only your form. This file writes to the database without validating what it receives \(and, in the worst case, without checking who is calling\), so attackers can change other users' records or inject unexpected fields.

**How an attacker would use it.** Finds the action's id in the page's JavaScript, then sends it hand-crafted arguments \(another user's id, a negative price, a huge text\) that your form would never send.

**How to fix.** In each action, first get the current user and reject anonymous calls, then validate the input with a schema \(e.g. `const data = Schema.parse(input)` with zod\) and only write the fields you expect, scoped to that user.

- `app/actions.ts:5`: Actions in this file \(starting with updateOrderAddress\) neither check the user nor validate input.

  ```text
      4  
  >   5  export async function updateOrderAddress(orderId: number, address: string) {
      6    await supabase.from("orders").update({ shipping_address: address }).eq("id", orderId);
  ```

  Why is this a finding?

  - Line 5 has `updateOrderAddress`.
  - The same file has `.update(` \(line 6\), which this rule needs to apply.
  - None of the safeguards this rule looks for appear anywhere in the file.


Learn more: <https://nextjs.org/docs/app/guides/data-security#server-actions>

### JWT / session secret written in the code · `LP-SEC-008`

**High** · Secrets · 1 location

**What is wrong.** This secret signs your login tokens or session cookies. Anyone who reads it \(in git, in a leaked zip, in a screenshot\) can sign their own token and log in as any user, including admins.

**How an attacker would use it.** Uses the secret to sign their own session token saying "I am the admin", and your server trusts it.

**How to fix.** Generate a long random secret \(`openssl rand -base64 32`\), keep it in a server-only environment variable \(JWT\_SECRET / AUTH\_SECRET\) and read it with process.env. Changing it logs everyone out, which is what you want.

- `lib/auth.ts:4`: The signing secret is the literal "my-super-secret-jwt-key-2024".

  ```text
      3  export function createSession(userId: string) {
  >   4    return jwt.sign({ sub: userId }, "my-super-secret-jwt-key-2024", { expiresIn: "7d" });
      5  }
  ```

  Why is this a finding?

  - Line 4 has `"my-super-secret-jwt-key-2024"`.


Learn more: <https://cheatsheetseries.owasp.org/cheatsheets/JSON_Web_Token_for_Java_Cheat_Sheet.html>

### .env file with secrets goes into git · `LP-SEC-010`

**High** · Secrets · 1 location

**What is wrong.** This .env file holds secrets and is not ignored by git, so it gets pushed with your code. Anyone with access to the repository \(or to a public fork, a zip export or a leaked laptop\) gets every key in it. Deleting the file later does not remove it from git history.

**How an attacker would use it.** Gets access to the repository \(a public fork, an ex-collaborator, a leaked zip\) and reads every key from the file or from git history.

**How to fix.** Add `.env*` \(and `!.env.example`\) to .gitignore, run `git rm --cached <file>`, rotate every key listed, and keep a .env.example with empty values to document what is needed.

- `.env:4`: `.env` is committed to git with: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY.

  ```text
      3  # needed by the admin page
  >   4  NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw
      5  
  ```

  Why is this a finding?

  - Line 4 has `NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=eyJhbGciOi…lYWw`.
  - `.env` is committed to git with: NEXT\_PUBLIC\_SUPABASE\_SERVICE\_ROLE\_KEY.


Learn more: <https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/removing-sensitive-data-from-a-repository>

### Supabase view bypasses Row Level Security · `LP-SUPA-004`

**High** · Data · 1 location

**What is wrong.** Postgres views run with the permissions of their creator, not of the person asking. A view in the `public` schema is reachable through the Supabase API, so it hands out rows from tables that RLS was supposed to protect.

**How an attacker would use it.** Requests the view through /rest/v1/&lt;view\> with the anon key and receives rows that RLS hides in the original tables.

**How to fix.** Recreate the view with `with (security_invoker = true)` \(Postgres 15+\), or run `alter view <name> set (security_invoker = true);`, or move it to a schema that is not exposed. Materialized views cannot use RLS: revoke access with `revoke select on <name> from anon, authenticated;`.

- `supabase/migrations/20240501120000_init.sql:30`: View `public.order_totals` runs with its owner's rights, bypassing the RLS of the tables it reads.

  ```text
     29  
  >  30  create view public.order_totals as
     31    select user_id, sum(total_cents) as total from public.orders group by user_id;
  ```

  Why is this a finding?

  - Line 30 has `create view public.order_totals as`.
  - View `public.order_totals` runs with its owner's rights, bypassing the RLS of the tables it reads.


Learn more: <https://supabase.com/docs/guides/database/database-advisors?lint=0010_security_definer_view>

### Stripe secret key exposed · `LP-SEC-002`

**Medium** · Secrets · 1 location · automatic fix

**What is wrong.** A Stripe secret key \(sk\_live\_ / rk\_live\_\) can create charges, issue refunds to any card, and read your customers and payouts. If it is in your code or your site, attackers can take money out of your account. Test keys \(sk\_test\_\) cannot move real money but still expose your test data.

**How an attacker would use it.** Copies the key and calls the Stripe API directly: lists your customers, issues refunds to their own card or reads your payouts.

**How to fix.** Roll the key in the Stripe dashboard \(Developers \> API keys\), store the new one in a server-only environment variable \(STRIPE\_SECRET\_KEY\) and call Stripe only from server code. The browser only ever needs the publishable key \(pk\_\).

- `lib/stripe.ts:3`

  ```text
      2  
  >   3  export const stripe = new Stripe("sk_test_51…nly9");
      4  
  ```

  Why is this a finding?

  - Line 3 has `sk_test_51…nly9`.


Learn more: <https://docs.stripe.com/keys>

### Browser security headers are not configured · `LP-CFG-001`

**Low** · Config · 1 location

**What is wrong.** Security headers tell browsers to block common attacks: a Content-Security-Policy limits which scripts may run \(reducing the damage of XSS\), X-Frame-Options stops other sites from framing yours to trick clicks, and X-Content-Type-Options stops file-type confusion.

**How an attacker would use it.** Uses another weakness, such as an XSS or a page loaded inside an invisible frame on their site, and nothing in the browser stops it.

**How to fix.** Add them where your host reads headers: `headers()` in next.config, `"headers"` in vercel.json or firebase.json, or a `_headers` file on Netlify. Start with `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff` and a Content-Security-Policy.

- `next.config.js:1`: Missing headers: Content-Security-Policy, X-Frame-Options, X-Content-Type-Options.

  ```text
  >   1  /** @type {import('next').NextConfig} */
      2  const nextConfig = {
  ```

  Why is this a finding?

  - Line 1 has `/** @type {import('next').NextConfig} */`.
  - Missing headers: Content-Security-Policy, X-Frame-Options, X-Content-Type-Options.


Learn more: <https://nextjs.org/docs/app/api-reference/config/next-config-js/headers> · <https://owasp.org/www-project-secure-headers/>

### Source maps published in production · `LP-CFG-003`

**Low** · Config · 1 location

**What is wrong.** Source maps rebuild your original, readable source code in the browser's DevTools, with comments, internal API routes and business logic. That makes it much easier to find the next hole.

**How an attacker would use it.** Opens DevTools \> Sources and reads your original code, comments included, looking for hidden routes, admin checks and keys.

**How to fix.** Turn them off for production \(`productionBrowserSourceMaps: false` in next.config, `build.sourcemap: false` or `"hidden"` in vite.config\) and upload maps privately to your error tracker if you need them.

- `next.config.js:5`

  ```text
      4    // easier debugging in production
  >   5    productionBrowserSourceMaps: true,
      6  };
  ```

  Why is this a finding?

  - Line 5 has `productionBrowserSourceMaps: true`.


Learn more: <https://nextjs.org/docs/app/api-reference/config/next-config-js/productionBrowserSourceMaps> · <https://vite.dev/config/build-options#build-sourcemap>

## Technical details

- Tool: `lockpick 0.3.1`
- Rule set: `b958671f20c0aa9b`
- Format: `lockpick.report.v1`
- Date: `2026-12-09`
- Folder: `examples/next-supabase-vulnerable`
- Project markers: `package.json`
- Files scanned: 15
- Rules run: 34
- SQL files: 1
- Tables: 3
- Packages: 6
- Advisory base \(OSV\): December 5, 2026 \(built in, most used packages\)
- Scan time: 102 ms
