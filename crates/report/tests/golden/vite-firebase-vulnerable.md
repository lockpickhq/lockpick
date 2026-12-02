# Security report

Security report · March 4, 2026 · Lockpick 0.1.2

## Summary

**Overall score: D · 44/100**

> This app has flaws that expose data, keys or money right now. Fix the critical items before you share the app with anyone.

- We found 9 different problems, in 13 places in the code.
- 7 are critical: someone can exploit them today, without special skills.
- 4 of those places have an automatic fix in Lockpick; the others come with step-by-step instructions.

| Critical | High | Medium | Low |
|---:|---:|---:|---:|
| 7 | 3 | 1 | 2 |

## Score by category

| | score | | |
|---|---:|:---:|---|
| Data | 21 | F | 4 · critical |
| Secrets | 19 | F | 5 · critical |
| Routes and auth | 100 | A+ | No findings. |
| Payments | 100 | A+ | No findings. |
| Dependencies | 49 | D | 2 · high |
| Config | 86 | B | 2 · low |

## Findings

### Firestore security rules open to everyone · `LP-FB-001`

**Critical** · Data · 1 location

**What is wrong.** Your Firestore rules allow access without checking who is asking \(`if true`, no condition, or the 30-day "test mode" date\). The Firebase config in your site is public, so anyone can use it to read, overwrite or delete every document.

**How an attacker would use it.** Copies the Firebase config from your page's JavaScript and uses the Firebase SDK in their own script to list, change or delete every document.

**How to fix.** Require a signed-in user and check ownership, e.g. `allow read, write: if request.auth != null && request.auth.uid == userId;` inside `match /users/{userId}`. Deploy with `firebase deploy --only firestore:rules`.

- `firestore.rules:5`: Anyone can read, write these documents.

  ```text
      4      match /{document=**} {
  >   5        allow read, write: if true;
      6      }
  ```


Learn more: <https://firebase.google.com/docs/firestore/security/insecure-rules>

### Firebase Realtime Database open to everyone · `LP-FB-003`

**Critical** · Data · 2 locations

**What is wrong.** `".read": true` or `".write": true` lets anyone on the internet dump or overwrite your whole Realtime Database with a single request to https://&lt;project\>.firebaseio.com/.json

**How an attacker would use it.** Requests https://&lt;project\>.firebaseio.com/.json once and gets the whole database, or sends a PUT that replaces it.

**How to fix.** Use auth-based rules, e.g. `".read": "auth != null && auth.uid === $uid"` under `"users": { "$uid": { ... } }`, then deploy with `firebase deploy --only database`.

- `database.rules.json:3`: Anyone can read the database.

  ```text
      2    "rules": {
  >   3      ".read": true,
      4      ".write": true
  ```

- `database.rules.json:4`: Anyone can write the database.

  ```text
      3      ".read": true,
  >   4      ".write": true
      5    }
  ```


Learn more: <https://firebase.google.com/docs/database/security>

### OpenAI API key exposed · `LP-SEC-004`

**Critical** · Secrets · 2 locations · automatic fix

**What is wrong.** With your OpenAI key, anyone can run models on your bill. Bots find leaked keys within minutes and can burn thousands of dollars in a day. A key used from the browser is always leaked: anyone can open DevTools and copy it.

**How an attacker would use it.** A bot scraping GitHub and websites picks up the key within minutes and resells it or burns your credit running models.

**How to fix.** Revoke the key at platform.openai.com/api-keys, create a new one, keep it in a server-only OPENAI\_API\_KEY variable and call OpenAI from a server route that checks who is asking. Set a monthly spending limit.

- `.env:3`

  ```text
      2  VITE_FIREBASE_PROJECT_ID=lockpick-demo-notes
  >   3  VITE_OPENAI_API_KEY=sk-proj-Lk…3Kd5
      4  
  ```

- `dist/assets/index-4f2a9c1e.js:1`

  ```text
  >   1  …ini",messages:[{role:"user",content:`Summarize: ${t}`}]},{headers:{Authorization:"Bearer sk-proj-Lk…3Kd5"}});return e.data.choices[0].message.content}export{s};
      2  
  ```


Learn more: <https://help.openai.com/en/articles/5112595-best-practices-for-api-key-safety>

### Secret stored in a public \(browser\) environment variable · `LP-SEC-009`

**Critical** · Secrets · 2 locations · automatic fix

**What is wrong.** Variables starting with NEXT\_PUBLIC\_, VITE\_, REACT\_APP\_ or EXPO\_PUBLIC\_ are copied into the JavaScript that every visitor downloads. Putting a secret key there publishes it to the whole internet, even if the .env file itself is never committed.

**How an attacker would use it.** Opens your site, searches the downloaded JavaScript for the variable's value and copies the key. No hacking needed.

**How to fix.** Rename the variable without the public prefix \(lockpick fix does it\), rotate the key because it was already published, and move the code that uses it to the server \(a Next.js route handler, a Supabase Edge Function or a Firebase Function\). Then rebuild and redeploy.

- `.env:3`: VITE\_OPENAI\_API\_KEY is inlined into the JavaScript sent to every browser.

  ```text
      2  VITE_FIREBASE_PROJECT_ID=lockpick-demo-notes
  >   3  VITE_OPENAI_API_KEY=sk-proj-Lk…3Kd5
      4  
  ```

- `src/lib/ai.ts:7`: VITE\_OPENAI\_API\_KEY is inlined into the JavaScript sent to every browser.

  ```text
      6      { model: "gpt-4o-mini", messages: [{ role: "user", content: `Summarize: ${text}` }] },
  >   7      { headers: { Authorization: `Bearer ${import.meta.env.VITE_OPENAI_API_KEY}` } },
      8    );
  ```


Learn more: <https://nextjs.org/docs/app/guides/environment-variables#bundling-environment-variables-for-the-browser> · <https://vite.dev/guide/env-and-mode>

### Dependency with a known vulnerability · `LP-DEP-001`

**High** · Dependencies · 2 locations

**What is wrong.** A package installed in this project has a publicly known vulnerability \(CVE / GitHub advisory\). Attackers scan the internet for apps running vulnerable versions, especially of frameworks like Next.js, because the exploit is already written.

**How an attacker would use it.** Looks up the version your site runs, downloads the public exploit for that advisory and points it at your site.

**How to fix.** Upgrade to the fixed version shown \(`npm install <package>@<version>`, or the pnpm/yarn/bun equivalent\), run your tests, and redeploy. Lockpick checks an offline snapshot of advisories; pass `--osv-db <folder>` with an OSV export for full coverage.

- `package.json:13`: axios@1.6.0 has 1 known vulnerability: CVE-2025-27152 \(high\): axios sends requests \(and credentials\) to absolute URLs, enabling SSRF

  ```text
     12      "react-dom": "18.2.0",
  >  13      "axios": "1.6.0",
     14      "vite": "5.0.0"
  ```

  The proof: Installed version 1.6.0 \(from pnpm-lock.yaml\). Fixed in 1.8.2: run `npm install axios@1.8.2`.

- `package.json:14`: vite@5.0.0 has 1 known vulnerability: CVE-2025-30208 \(medium\): Vite dev server lets attackers read arbitrary files \(server.fs.deny bypass\)

  ```text
     13      "axios": "1.6.0",
  >  14      "vite": "5.0.0"
     15    }
  ```

  The proof: Installed version 5.0.0 \(from pnpm-lock.yaml\). Fixed in 5.4.15: run `npm install vite@5.4.15`.


Learn more: <https://osv.dev>

### Firebase Storage rules open to everyone · `LP-FB-002`

**High** · Data · 1 location

**What is wrong.** Anyone can list and download the files your users uploaded \(documents, photos, invoices\) or upload their own: your bucket becomes free hosting for malware and you pay the bill.

**How an attacker would use it.** Uses the public config to list the bucket and download your users' uploads, or uploads malware and serves it from your domain.

**How to fix.** Scope files by user, e.g. `match /users/{uid}/{file=**} { allow read, write: if request.auth != null && request.auth.uid == uid; }`, and limit size and type with `request.resource.size` and `contentType`.

- `storage.rules:5`: Anyone can read, write these files.

  ```text
      4      match /{allPaths=**} {
  >   5        allow read, write;
      6      }
  ```


Learn more: <https://firebase.google.com/docs/storage/security>

### .env file with secrets goes into git · `LP-SEC-010`

**High** · Secrets · 1 location

**What is wrong.** This .env file holds secrets and is not ignored by git, so it gets pushed with your code. Anyone with access to the repository \(or to a public fork, a zip export or a leaked laptop\) gets every key in it. Deleting the file later does not remove it from git history.

**How an attacker would use it.** Gets access to the repository \(a public fork, an ex-collaborator, a leaked zip\) and reads every key from the file or from git history.

**How to fix.** Add `.env*` \(and `!.env.example`\) to .gitignore, run `git rm --cached <file>`, rotate every key listed, and keep a .env.example with empty values to document what is needed.

- `.env:3`: `.env` is committed to git with: VITE\_OPENAI\_API\_KEY.

  ```text
      2  VITE_FIREBASE_PROJECT_ID=lockpick-demo-notes
  >   3  VITE_OPENAI_API_KEY=sk-proj-Lk…3Kd5
      4  
  ```


Learn more: <https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/removing-sensitive-data-from-a-repository>

### Browser security headers are not configured · `LP-CFG-001`

**Low** · Config · 1 location

**What is wrong.** Security headers tell browsers to block common attacks: a Content-Security-Policy limits which scripts may run \(reducing the damage of XSS\), X-Frame-Options stops other sites from framing yours to trick clicks, and X-Content-Type-Options stops file-type confusion.

**How an attacker would use it.** Uses another weakness, such as an XSS or a page loaded inside an invisible frame on their site, and nothing in the browser stops it.

**How to fix.** Add them where your host reads headers: `headers()` in next.config, `"headers"` in vercel.json or firebase.json, or a `_headers` file on Netlify. Start with `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff` and a Content-Security-Policy.

- `firebase.json:1`: Missing headers: Content-Security-Policy, X-Frame-Options, X-Content-Type-Options.

  ```text
  >   1  {
      2    "hosting": {
  ```


Learn more: <https://nextjs.org/docs/app/api-reference/config/next-config-js/headers> · <https://owasp.org/www-project-secure-headers/>

### Source maps published in production · `LP-CFG-003`

**Low** · Config · 1 location

**What is wrong.** Source maps rebuild your original, readable source code in the browser's DevTools, with comments, internal API routes and business logic. That makes it much easier to find the next hole.

**How an attacker would use it.** Opens DevTools \> Sources and reads your original code, comments included, looking for hidden routes, admin checks and keys.

**How to fix.** Turn them off for production \(`productionBrowserSourceMaps: false` in next.config, `build.sourcemap: false` or `"hidden"` in vite.config\) and upload maps privately to your error tracker if you need them.

- `vite.config.ts:6`

  ```text
      5    plugins: [react()],
  >   6    build: { sourcemap: true },
      7  });
  ```


Learn more: <https://nextjs.org/docs/app/api-reference/config/next-config-js/productionBrowserSourceMaps> · <https://vite.dev/config/build-options#build-sourcemap>

## Technical details

- Tool: `lockpick 0.1.2`
- Rule set: `f6b2fd7b534e4c6e`
- Format: `lockpick.report.v1`
- Date: `2026-03-04`
- Folder: `.`
- Project markers: `database.rules.json, firebase.json, firestore.rules, package.json, storage.rules`
- Files scanned: 14
- Rules run: 24
- Packages: 4
- Scan time: 0 ms
