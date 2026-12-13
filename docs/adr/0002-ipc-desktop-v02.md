# ADR 0002: IPC do desktop na v0.2 (comandos, eventos, permissões)

- **Status:** proposto para a fase 2 (Experiência). Mudanças depois do merge: PR que edita este arquivo, revisado pelo Desktop-Rust e pelo Desktop-UI.
- **Dono:** Desktop-Rust (`apps/desktop/src-tauri/**`).
- **Quem segue:** Desktop-UI (`apps/desktop/src/**`, em especial `src/lib/api.ts` e `src/lib/types.ts`), Integrações (fase 3), Segurança (revisão).
- **Base:** ADR 0001 (laudo v1, `FixPlan::token`/`apply_tx`, `FixProgress`).

Este documento fecha a fronteira entre a página (Svelte) e o Rust no app desktop. A regra é a da v0.1, agora escrita e testada: **a página pede, o Rust decide**. Caminhos, rede, disco fora do projeto, diálogos e notificações só acontecem no Rust; a página só chama os comandos listados aqui.

---

## 1. Regras gerais

1. **Lista fechada de comandos.** O `build.rs` declara no `AppManifest` exatamente os comandos da seção 3. Cada um vira a permissão `allow-<comando>` e a capability `main` concede só essas. Comando fora da lista é recusado pelo Tauri antes de chegar ao Rust (teste em `src-tauri/tests/ipc.rs`). Comando novo = editar este ADR + o manifesto + a capability no mesmo PR.
2. **Nenhum plugin exposto à página.** Diálogo, atualização, notificação, instância única e vigilância são chamados só pelo Rust. A capability não tem `dialog:*`, `updater:*`, `notification:*`, `fs:*`, `shell:*` nem `http:*`.
3. **Caminhos autorizados (D27).** Todo comando que recebe `path` (ou que chega num caminho por um id) exige que a pasta, já canônica, seja uma das que o usuário escolheu nesta sessão (diálogo, arrastar na janela, arrastar no ícone do app, argumento de linha de comando) ou uma do histórico que ainda existe e continua sendo pasta. Subpasta de uma pasta autorizada **não** é autorizada: o projeto é a raiz inteira. Raiz de disco, pasta pessoal e qualquer pasta acima dela (`C:\Users`, `/home`), pasta do sistema e o topo de Documentos, Área de Trabalho, Downloads e OneDrive nunca são autorizadas, venham de onde vierem. O comando usa a raiz canônica que a checagem devolveu, sem resolver a string da página de novo. Fora disso, o erro é `not-authorized` (seção 2).
4. **Ids são opacos.** `project_id`, `scan_id`, `backup_id`, `tx_id` só aceitam `[A-Za-z0-9-]`, até 64 caracteres, e nunca um nome reservado do Windows (`CON`, `NUL`, `COM1`...). `ruleId` tem até 32 caracteres do mesmo conjunto e `token` é exatamente 32 caracteres hex minúsculos. Qualquer outra coisa é recusada antes de tocar o disco.
5. **Erros** chegam como `AppError` (seção 2), nunca como texto solto.
6. **Rede (D26).** Só o módulo `net` do Rust abre conexão, só para hosts fixos e só com o recurso ligado. O cliente HTTP só aceita HTTPS, não manda `Referer` e só segue redirecionamento (até 5) para os hosts do recurso; o pacote de atualização também precisa estar nesses hosts. Recurso nunca perguntado fica desligado. A CSP continua `connect-src ipc: http://ipc.localhost`. Com tudo desligado, uma sessão inteira faz 0 conexões (`src-tauri/tests/net.rs`: o processo usa um proxy local que conta as conexões; ligar `updates` no fim prova que o proxy vê o tráfego, e só `CONNECT github.com:443`).
7. **Sem telemetria.** Nada é enviado sobre uso, erros ou conteúdo. A única coisa que pode sair na v0.2 é a checagem de atualização, se ligada.

## 2. Erros

```ts
type AppError = {
  en: string;            // texto pronto para o usuário
  pt: string;
  code?: ErrorCode;      // novo, opcional: a UI escolhe o estado (D7) sem ler o texto
};
type ErrorCode =
  | "cancelled"          // cancel_scan interrompeu a varredura
  | "not-found"          // pasta/arquivo sumiu
  | "not-a-folder"       // o caminho é um arquivo
  | "permission"         // o sistema recusou ler/gravar
  | "not-authorized"     // pasta nunca escolhida (D27)
  | "not-project"        // reservado: hoje a pasta vazia não é erro (status "empty" no laudo)
  | "not-utf8"           // o fix recusou um arquivo que não é UTF-8
  | "too-many-files"     // reservado para o limite de projeto enorme (D7)
  | "stale-plan"         // o projeto mudou desde a prévia: token diferente
  | "conflict"           // duas regras no mesmo trecho
  | "edited-since"       // desfazer recusado: arquivo editado depois do fix
  | "pending-tx"         // há transação interrompida; chame tx_recover
  | "no-autofix"
  | "network-off"        // recurso de rede desligado (D26)
  | "keychain"           // chaveiro do sistema indisponível (D28)
  | "other";
```

`code` é aditivo: a página trata código desconhecido ou ausente como `other` e mostra a mensagem genérica.

## 3. Comandos

Os nomes dos argumentos estão como a página manda (camelCase; o Tauri converte). Os tipos de retorno estão em TypeScript; os que já existem em `src/lib/types.ts` mantêm o nome.

### 3.1 Pastas e varredura (já existiam)

| Comando | Argumentos | Retorno | Notas |
|---|---|---|---|
| `pick_folder` | — | `FolderInfo \| null` | Abre o diálogo do sistema e autoriza a pasta escolhida. |
| `inspect_folder` | `path` | `FolderInfo` | Exige pasta autorizada. |
| `scan_project` | `path`, `onProgress: Channel<Progress>` | `Report` (ReportView) | Igual à v0.1. |
| `list_projects` | — | `ProjectEntry[]` | Lê só o índice; não abre varreduras. |
| `list_history` | `projectId`, `limit?`, `before?` | `ScanSummary[]` | **Mudou:** paginado (D29). Sem `limit` devolve tudo, como antes. `before` = `scanned_at` do último item recebido. Lê um índice por projeto, não as varreduras inteiras. |
| `load_scan` | `projectId`, `scanId` | `Loaded` | |
| `forget_project` | `projectId` | `ForgetResult` | **Mudou:** apaga também os backups do projeto (D28) e para a vigilância (D19). `{ scans: number, backups: number }`. |

| `cancel_scan` | — | `void` | Novo (D7). Cancela a varredura em andamento; a `scan_project` dela rejeita com `code: "cancelled"` e nada vai para o histórico. Sem varredura em andamento, não faz nada. |
| `open_example` | — | `FolderInfo` | Novo (D1). Copia o `examples/next-supabase-vulnerable` embutido no binário para uma pasta temporária nova (nome novo a cada chamada) e autoriza **só** essa pasta. Nunca lê nem grava pasta do usuário. Depois a página chama `scan_project` com o `path`. |

`FolderInfo` ganha:
- `pending_tx: string[]`: ids de transações interrompidas no projeto (ver 3.3). Vazio no caso normal.
- `example: boolean`: `true` só para a pasta criada por `open_example`.

**`Report` (ReportView) ganha** (tudo opcional para quem lê laudos antigos do histórico):

```ts
status: "ok" | "empty";                  // Report::is_project(); "empty" = pasta sem projeto, sem nota
scorecard: {                             // Report::scorecard() do motor (ADR 0001 §1.5)
  overall: number | null; grade: string | null;
  categories: { id: CategoryId; score: number; tenths: number; grade: string;
                findings: number; worst: Severity | null }[];
};
skipped: { path: string; reason: "too-large" | "not-utf8-name" | "unreadable" | "path-too-long" | "walk-error" | "other" }[];
type CategoryId = "data" | "secrets" | "auth" | "payments" | "dependencies" | "config" | "ai-cost" | "privacy" | "other";
```

`FindingView.category` **muda de sentido**: passa a ser o id da categoria de nota (`Report::category_of(rule_id)`), igual ao `scorecard`. A stack (supabase, nextjs, ...) vai para o campo novo `FindingView.stack: string[]`, usado pelo filtro "stack" do D2.

**`FindingView` ganha também** (D8, tecla `E`): `levels: { plain: L; dev: L; audit: L }` (as três explicações da regra v2, `Rule::explain_for`), `cwe: string[]` e `owasp: string[]`. `explain` continua sendo o nível `dev`.

**`ScanSummary` ganha** `categories: { id: CategoryId; score: number; tenths: number }[]`, na ordem do scorecard (tendência por categoria do D6). Vazio em varreduras de pasta sem projeto.

### 3.2 Correção (migrada para `FixPlan::token` + `apply_tx`)

| Comando | Argumentos | Retorno | Notas |
|---|---|---|---|
| `fix_preview` | `path`, `ruleId` | `FixPreview` | O `token` agora é o `FixPlan::token()` do motor (32 hex). `FixPreview` ganha `conflicts: { file: string, rules: string[] }[]`; com conflito, `fix_apply` recusa com `conflict`. |
| `fix_apply` | `path`, `ruleId`, `token`, `onProgress?: Channel<FixProgress>` (opcional: sem ele, a v0.1 continua funcionando) | `FixResult` | Grava pelo `apply_tx` (diário, rollback). `onProgress` recebe o `FixProgress` do ADR 0001 §3. O backup de desfazer é gravado antes, fora do projeto e cifrado (seção 3.4); se a transação falhar, ele é apagado. Quando o fix é desfeito, o backup deixa de guardar o conteúdo antigo. |
| `fix_undo` | `backupId` | `Report` | **Mudou:** a raiz guardada no backup também passa pela checagem de pasta autorizada. |

O lote (`selection` com várias regras e fingerprints) é da fase 3 (Fix-lote); o formato será `fix_preview { path, selection: { rules: string[], fingerprints: string[] } }`, com `ruleId` continuando aceito.

### 3.3 Recuperação de transação (novo)

| Comando | Argumentos | Retorno | Notas |
|---|---|---|---|
| `tx_recover` | `path` | `Recovered[]` | Desfaz as transações interrompidas (motor `fix::recover`). `Recovered = { tx_id, restored: string[], conflicts: string[] }`. Com `conflicts` não vazio, a UI mostra os arquivos e pede para o usuário conferir. |

A UI descobre que precisa disso pelo `pending_tx` do `FolderInfo` e pelo erro `pending-tx`.

### 3.4 Backups (D28, novo)

| Comando | Argumentos | Retorno |
|---|---|---|
| `backup_status` | — | `BackupStatus` |
| `backup_set_retention` | `days: number` (1–365) | `BackupStatus` |

```ts
type BackupStatus = {
  encrypted: true;                    // sempre: não existe modo sem cifra
  key_store: "system" | "file";       // "file" = chaveiro indisponível; a chave fica num arquivo 0600 no diretório do app. A UI mostra um aviso.
  retention_days: number;             // padrão 30
  count: number;
  bytes: number;
};
```

Cada backup é um arquivo `backups/<id>.lpb`: `LPB1` + nonce de 24 bytes + XChaCha20-Poly1305, com o id do backup como dado associado (um arquivo renomeado para outro id não abre). A chave (256 bits, aleatória, uma por usuário) fica no chaveiro do sistema: Gerenciador de Credenciais no Windows, Keychain no macOS, Secret Service no Linux. Sem chaveiro, ela fica em `backup.key` no diretório do app, `0600`, e `key_store` vira `"file"`. No Unix a pasta é `0700` e os arquivos `0600`. Backups vencidos são apagados ao abrir o app e a cada hora; um arquivo que não dá para apagar não impede os outros. Backups em texto da v0.1 (`backups/<id>.json`) são cifrados na primeira abertura da v0.2 e o original em texto é apagado.

### 3.5 Privacidade e rede (D26, novo)

| Comando | Argumentos | Retorno |
|---|---|---|
| `privacy_list` | — | `NetFeature[]` |
| `privacy_set` | `id: NetFeatureId`, `enabled: boolean` | `NetFeature[]` |

```ts
type NetFeatureId = "updates" | "advisory-db" | "github"; // depois: "webhooks", "live-proof"
type NetFeature = {
  id: NetFeatureId;
  enabled: boolean;
  asked: boolean;                     // false: a UI ainda não perguntou (primeira execução, D23)
  hosts: string[];                    // exatamente para onde pode conectar
  purpose: { en: string; pt: string };
  sends: { en: string; pt: string };  // o que sai, em linguagem simples
  channel?: "stable" | "beta";        // só em "updates": o canal seguido
};
```

`updates` pode conectar a `github.com`, `objects.githubusercontent.com` e `release-assets.githubusercontent.com` (onde o GitHub serve os arquivos das releases).

`advisory-db` (F7, botão "Atualizar base") pode conectar aos mesmos três hosts, só quando o usuário clica; começa desligado como `updates`.

`github` (DK4 a DK6) pode conectar a `github.com` (device flow), `api.github.com` (API) e `codeload.github.com` (download do repositório para varrer). Começa desligado; liga quando o usuário clica em Conectar e desliga ao desconectar.

#### 3.5.1 GitHub (DK4)

| Comando | Argumentos | Retorno | Notas |
|---|---|---|---|
| `github_status` | — | `GithubStatus` | Sem rede. `configured` é falso num build sem `LOCKPICK_GITHUB_CLIENT_ID`; `login` é a conta conectada ou `null`. |
| `github_connect` | — | `DeviceCode` | Liga o `github` e pede um código ao `github.com/login/device/code` com o client id do App `lockpick-desktop` (público; não existe client secret). O `device_code` fica no Rust; a página recebe o `user_code` e `verification_uri`, que é sempre `https://github.com/login/device` (outra resposta é recusada). |
| `github_wait` | — | `GithubStatus` | Pergunta ao GitHub no intervalo que ele pediu (mínimo 5 s, `slow_down` respeitado) até o usuário digitar o código, recusar ou o código expirar. O token vai direto para o chaveiro do sistema (`com.getlockpick.desktop` / `github-token`); sem chaveiro, erro `keychain` e nada é gravado. Nunca em arquivo, nunca para a página. |
| `github_cancel` | — | `void` | Encerra o `github_wait` em andamento com `cancelled`. |
| `github_disconnect` | — | `GithubStatus` | Apaga o token do chaveiro e desliga o `github`. Revogar o App na conta é no GitHub (`github_open("authorizations")`). |
| `github_repos` | — | `RepoList` | Repositórios de todas as instalações do App que o usuário vê (`/user/installations/{id}/repositories`), no máximo 2000, nomes conferidos (`owner/name`, só `[A-Za-z0-9._-]`). Um 401 apaga o token e dá `github-auth`. Um token prestes a expirar é renovado antes com o `refresh_token`; se o GitHub recusar, o token é apagado e o erro é `github-auth`. |
| `github_open` | `page: "device" \| "install" \| "authorizations"` | `void` | Abre no navegador do sistema uma das três páginas fixas do GitHub. A página nunca dá uma URL. |

```ts
type GithubStatus = { configured: boolean; login: string | null; enabled: boolean; hosts: string[] };
type DeviceCode = { user_code: string; verification_uri: "https://github.com/login/device"; expires_in: number };
type RepoList = { repos: { full_name: string; private: boolean; archived: boolean; default_branch: string; pushed_at: string | null }[]; truncated: boolean; install_url: string };
```

Códigos de erro novos: `keychain` (sem chaveiro do sistema) e `github-auth` (o GitHub recusou ou expirou a conexão: conectar de novo).

#### 3.5.2 Varrer um repositório do GitHub (DK5)

| Comando | Argumentos | Retorno | Notas |
|---|---|---|---|
| `github_fetch` | `fullName` (`owner/name` ou o endereço no github.com) | `FolderInfo` | Precisa só do recurso `github` ligado em Privacidade: com o GitHub conectado usa o token; sem conexão lê repositórios públicos (limite menor do GitHub por hora). Erros: `not-found` (não existe, ou é privado e não há conexão / o App não tem acesso), `offline` (inclusive o limite por hora). Baixa o commit mais novo do branch padrão como o tarball do GitHub (`api.github.com/repos/{owner}/{name}/tarball/{sha}`, que redireciona para `codeload.github.com`; o token não segue o redirecionamento) e desempacota à mão numa pasta do cache do app (`<cache>/github/<owner>/<name>`, por usuário, nunca um `/tmp` compartilhado). Sem git: nenhum hook, filtro, `fsmonitor`, submódulo ou config do repositório roda ou é lido. Só arquivos e pastas comuns são escritos; links, hard links, dispositivos, `.git` e nomes que o Windows não aceita ficam de fora; um caminho que sai da pasta ou absoluto recusa o download inteiro. Limites: 300 MB baixados, 2 GB desempacotados, 200 mil entradas, 64 MB por arquivo. A pasta é concedida (como a do exemplo) e a página chama `scan_project` com ela. As pastas são apagadas quando o app fecha e no início seguinte. `FolderInfo.remote = { full_name, branch, sha, private }`; o histórico do projeto guarda `remote` (o `owner/name`) para "varrer de novo" baixar outra vez. |

Uma pasta baixada é uma cópia temporária: `watch_start` a recusa (`not-authorized`) e a página não mostra a vigia nela.

O painel "Privacidade" lista `privacy_list()` inteiro. Desligar um recurso fecha o que estiver em andamento.

### 3.6 Atualização (D23, novo)

| Comando | Argumentos | Retorno | Notas |
|---|---|---|---|
| `update_check` | — | `UpdateInfo \| null` | Erro `network-off` se `updates` estiver desligado. |
| `update_install` | `onProgress: Channel<UpdateProgress>` | `void` | Baixa, confere a assinatura minisign (obrigatória) e instala; o app reinicia. Pacote com assinatura errada é recusado. |
| `update_set_channel` | `channel: "stable" \| "beta"` | `void` | |

```ts
type UpdateInfo = { version: string; date: string | null; notes: string | null; channel: "stable" | "beta" };
type UpdateProgress = { stage: "downloading", done: number, total: number | null } | { stage: "verifying" } | { stage: "installing" };
```

Com `updates` ligado, o Rust checa sozinho ao abrir, a cada 24 h e quando a chave muda, e avisa pelo evento `update-available`. A checagem é um `GET` num arquivo estático, sem parâmetros nem placeholders: não manda versão, sistema nem id; o servidor vê só o IP, como em qualquer download.

- **stable:** `https://github.com/lockpickhq/lockpick-releases/releases/latest/download/latest.json` (o "latest" do GitHub pula pré-releases).
- **beta:** `https://github.com/lockpickhq/lockpick-releases/releases/download/beta/latest.json`; o `release.yml` troca esse arquivo a cada tag, estável ou não.

O `latest.json` e as assinaturas saem do job `minisign` do `release.yml`, com a chave do environment `release` (a mesma assina o `SHA256SUMS.minisig` do `lockpick update`). A assinatura de cada pacote leva `version:<v>` no comentário assinado e o app exige isso (`requireSignedVersion`): um `latest.json` adulterado não consegue anunciar um pacote antigo, legítimo, como versão nova. O plugin confere a assinatura e o Rust confere de novo (`update::verify_package`, com teste de assinatura trocada, de outra chave e de versão errada). O plugin do updater é registrado só para o Rust; a capability não tem `updater:*`.

### 3.6.1 Base de alertas (F7)

| Comando | Argumentos | Retorno | Notas |
|---|---|---|---|
| `db_status` | — | `DbStatus` | A base que as varreduras usam: a instalada (se conferir) ou a embutida. Não conecta. |
| `db_update` | — | `DbUpdate` | Erro `network-off` se `advisory-db` estiver desligado; `offline` se ligado e sem conexão. Baixa `lockpick-osv.lpdb` e `.minisig` da release `osv-db` e chama a mesma função do `lockpick db update` (`osvdb::install`): assinatura minisign com a chave do motor, recusa base mais velha que a instalada ou a embutida, nada é gravado se uma checagem falhar. |

```ts
type DbStatus = { source: "bundled" | "downloaded"; generated: number; date: string; advisories: number; age_days: number; stale: boolean; broken: boolean };
type DbUpdate = { installed: boolean; status: DbStatus };
```

A pasta é a mesma da CLI (`LOCKPICK_OSV_DIR`, senão a pasta de cache do sistema): uma base instalada por um lado vale para o outro. Cada varredura usa a base instalada só depois de conferir a assinatura; uma que não confere não é usada (`broken: true`). `stale` é `true` com mais de 7 dias, como no `lockpick doctor`.

### 3.7 Vigilância (D19, novo)

| Comando | Argumentos | Retorno |
|---|---|---|
| `watch_start` | `path`, `lang?` | `WatchState` |
| `watch_stop` | `path` | `void` |
| `watch_list` | — | `WatchState[]` |
| `watch_set_notify` | `enabled: boolean`, `lang?` | `void` |
| `watch_get_notify` | — | `boolean` |

```ts
type WatchState = {
  project_id: string; path: string; since: number; last_scan_id: string | null;
  status: "watching" | "scanning" | "error"; checked_at: number | null;
  alert: AlertItem[];   // achados novos desde a varredura de referência, piores primeiro, até 50
  alert_total: number;  // contagem exata
  error: AppError | null;
};
type AlertItem = { fingerprint: string; rule_id: string; severity: Severity; title: L; file: string; line: number; regressed: boolean };
```

- `watch_start` só aceita pasta já escolhida (`Access::check`); a escolha fica salva e o projeto volta a ser vigiado quando o app abre. `watch_stop` aceita também o `path` que o `WatchState` mostra, para parar uma pasta que sumiu. `forget_project` para a vigilância.
- O Rust usa as notificações do próprio sistema (`notify`: ReadDirectoryChangesW, FSEvents, inotify), sem polling. Debounce de 500 ms, com teto de 2 s para pasta que nunca sossega (build escrevendo). Com transação de fix em andamento, espera ela terminar.
- Mudança que não inicia varredura: pastas que o engine pula (`SKIP_DIRS` do `project.rs`, mais `.next/cache`), caminhos que um `.lockpickignore` deixa de fora e os globs de `[paths] ignore` do `lockpick.toml`. Mexer num desses arquivos recarrega as regras e varre de novo.
- **Alerta:** achados da última revarredura que a varredura de referência (a última que o usuário rodou, ou a reconferência de um fix ou de um desfazer) não tinha, menos as regras de `[rules] disable` e os caminhos escondidos pelo `lockpick.toml`. Desfazer a mudança limpa o alerta; varrer, corrigir ou desfazer pelo app troca a referência.
- Cada revarredura que muda o conjunto de fingerprints vira um item do histórico com `kind: "watch"` (`ScanKind` ganha o valor `"watch"`). A comparação usa só fingerprint (ADR 0001 §1.4).
- **Notificação nativa** (desligável em Ajustes, ligada por padrão) só com a janela em segundo plano; leva regra, título, arquivo e linha, nunca trecho de código. O plugin de notificação é chamado só pelo Rust; a capability não tem `notification:*`. Se um achado que um fix tinha verificado volta, vem também o evento `watch-regressed`.
- Nada aqui usa a rede.

### 3.8 App e janela

| Comando | Argumentos | Retorno | Notas |
|---|---|---|---|
| `app_info` | — | `AppInfo` | Ganha `startup_ms` (do início do processo até a chamada) para a medição do D29. |
| `window_ready` | — | `void` | Novo (D29). A janela nasce invisível e aparece quando a página chama isto depois do primeiro conteúdo pintado; se a página não chamar em 1,5 s, o Rust mostra a janela assim mesmo. |
| `window_control` | `action: "minimize" \| "toggle-maximize" \| "close" \| "drag"` | `void` | Novo (DK1). A barra de título própria do Windows (sem moldura do sistema) e o arrastar/maximizar da barra no Windows e no macOS. Só estas quatro ações; a página continua sem nenhuma permissão `core:window:*`. |
| `fix_all_preview` | `path`, `rules?: string[]` | `FixAllPreview` | Novo (DK3). "Corrigir tudo" pelo `fix::plan_all_selection` do motor: `rules` são as regras que o usuário manteve (sem elas, toda regra com correção automática; vazio, nada). Devolve os patches por arquivo com as regras de cada um, as notas, `before`/`predicted` (a nota da varredura em memória com o plano escrito, não uma estimativa), `closes`, `manual`, `still_open`, `introduced`, `conflicts`, `ready` e o `token` exato dessa seleção. |
| `fix_all_apply` | `path`, `rules?: string[]`, `token`, `onProgress?: Channel<FixProgress>` | `FixResult` | Novo (DK3). Planeja de novo as mesmas regras, recusa se o `token` mudou, se há conflito ou se a conferência não passou (`ready`), grava o backup de desfazer e escreve tudo num só `apply_tx`: tudo ou nada, também se o app for morto no meio (o diário restaura). `rule_id` do resultado e do histórico: as regras separadas por vírgula. |
| `leak_check` | `path`, `fingerprint` | `LeakCheck` | Novo (DK10). Assistente de chave vazada: varre de novo, acha o achado de segredo pelo `fingerprint` e lê o valor no arquivo; o valor fica no Rust (e na memória da sessão, para conferir depois que a chave saiu dos arquivos) e a página recebe só `provider`, `known`, os arquivos que ainda têm o valor e `history: { commits, blobs, truncated } \| null`. O histórico é lido do `.git` do próprio projeto com `gix`, só leitura: sem processo `git`, sem hooks, sem config global, sem `alternates` nem `.git` que aponte para fora. |
| `open_provider` | `id` | `void` | Novo (DK10). Abre no navegador do sistema a página de chaves de um provedor de `leak/providers.json`. A página dá o `id`, nunca uma URL. |
| `export_report` | igual | igual | |
| `print_report` | — | `void` | |

## 4. Eventos (Rust → página)

A página só escuta (`core:event:allow-listen`/`allow-unlisten`); não emite.

| Evento | Payload | Quando |
|---|---|---|
| `open-folder` | `FolderInfo` | D24: o app foi aberto de novo com uma pasta (arrastada no ícone ou por argumento). Só sai depois do sim do usuário num diálogo do sistema (S5, seção 7); aí a pasta já está autorizada e a janela já foi focada. A UI abre/varre como num arrastar. |
| `update-available` | `UpdateInfo` | D23, só com `updates` ligado. |
| `watch-state` | `WatchState` | D19, a cada passo da vigilância (começou, varrendo, conferido, erro, referência nova). |
| `watch-update` | `{ project_id, scan_id, new: string[], gone: string[], report: Report }` | D19, a cada revarredura que muda algo. `new`/`gone` são fingerprints. |
| `watch-regressed` | `{ project_id, scan_id, findings: { fingerprint, rule_id, file, line }[] }` | D19, um achado já verificado como corrigido voltou. |
| `backup-warning` | `{ key_store: "file" }` | D28, uma vez por sessão se o chaveiro do sistema não estiver disponível. |

O arrastar na janela continua sendo o evento nativo do Tauri (`onDragDropEvent`).

## 5. Segurança da janela (S18)

- **CSP:** a atual, mais `trusted-types svelte-trusted-html lockpick-report`. **Hoje é modo só-nome:** limita quais políticas podem ser criadas, mas os sinks (`innerHTML`, `{@html}`) ainda aceitam string comum. O Svelte 5 já cria a `svelte-trusted-html` para os templates. O `require-trusted-types-for 'script'` liga quando o `{@html}` do `PrintReport.svelte` passar por uma política `lockpick-report` que recebe só HTML já escapado (pedido ao Desktop-UI); até lá, ligar quebraria a impressão do laudo.
- **Isolation pattern** do Tauri: as mensagens de IPC passam por um iframe isolado (`src-tauri/isolation/`). O hook encaminha como vieram só os comandos da seção 3 (com strings sem NUL e de tamanho razoável) e o encanamento de eventos/canais do `@tauri-apps/api`; o resto chega ao Rust renomeado para `lockpick_refused_by_isolation`, e a promessa rejeita com "not allowed". **O hook é um filtro de conveniência, não fronteira de segurança:** o Tauri cifra os argumentos mas não o nome do comando e não tem proteção contra replay, então um script já dentro da página consegue contorná-lo. A fronteira é o Rust: a ACL (`capabilities/main.json`) e as checagens de cada comando, que repetem tudo o que o hook confere (tamanho do `html`, ids, `ruleId`, `token`, NUL nos caminhos). O `style-src` libera só o hash do `<style>` que o próprio Tauri injeta para esconder esse iframe.
- **Capability única `main`**, só para a janela `main`, só com os `allow-<comando>` da seção 3 e `core:event:allow-listen`/`allow-unlisten`.
- **Fuzz/propriedade** dos argumentos: caminhos (`..`, links, junções, `\\?\`, UNC, NUL, Unicode), ids, `ruleId`, `token`, `format`, `days`. Propriedade: nenhuma entrada fora das pastas autorizadas leva a ler, varrer ou gravar.

## 6. Decisões e alternativas

- **Backups do desktop fora do projeto e cifrados** (no diretório do app), em vez do `.lockpick/backups` em texto que a CLI usa via `apply_with_backup`: o desktop guarda backups de vários projetos e eles têm segredos. Desde a 0.5 (S1) o diário do `apply_tx` também fica fora do projeto, cifrado e autenticado (seção 7): um diário dentro do projeto podia ser forjado por um repositório clonado.
- **Updater só no Rust** com endpoint estático: a página não consegue apontar o updater para outro servidor, e a checagem não carrega dados.
- **Instância única** com o plugin oficial; a pasta recebida pelo argumento é aberta só depois do sim do usuário num diálogo do sistema (S5, seção 7): qualquer programa pode iniciar o app com um argumento.
- **Cancelar varredura**: o motor ainda não aceita cancelamento no meio (ScanOptions não tem sinal de parada). Até o Motor-núcleo/Motor-desempenho acrescentar isso, `cancel_scan` responde na hora e descarta o resultado, e a varredura termina em segundo plano sem gravar nada. A interface não muda quando o motor parar de verdade.
- **Exemplo embutido no binário** (não como recurso do instalador): funciona igual em dev, nos testes e no app instalado, e a cópia sai de dados somente leitura do executável, nunca de uma pasta do disco.
- O que **não** precisa de IPC (combinado com o Desktop-UI): comparar varreduras (D5) usa `load_scan` duas vezes e diff por fingerprint na página; zoom (D8), densidade (D16), tema e idioma ficam na página.
- **Vigilância** revarre o projeto inteiro até o cache incremental do Motor-desempenho (M-P1) chegar; a interface acima não muda quando ele chegar.

## 7. Emenda 0.5: segurança P0 (S1 a S8)

| Comando | Argumentos | Retorno | Notas |
|---|---|---|---|
| `tx_recover` | `path`, `lang` | `Recovered[]` | **Mudou (S1).** O diário fica na pasta de dados do app (`tx/<hash da raiz>/<id>.lpj`), cifrado e autenticado com a chave do cofre (XChaCha20-Poly1305, com a raiz canônica e o id nos dados associados); nunca dentro do projeto. O Rust lista o que vai restaurar num diálogo do sistema e recupera exatamente essa lista depois do sim; com "não", erro `cancelled`. Um diário que não abre é posto de lado sem tocar arquivo. Diário de 0.3 em `.lockpick/tx` é ignorado; `FolderInfo.legacy_tx` avisa a página. |
| `fix_reveal` | `path`, `token`, `index`, `ruleId?`, `rules?` | `string` | **Novo (S2).** Os diffs de `fix_preview` e `fix_all_preview` chegam com os segredos que a correção move trocados por `\uE000secret:<índice>:<caracteres>\uE001` (e qualquer outra chave conhecida mascarada de vez). "Mostrar" pede um valor pelo índice; o plano é refeito e precisa ter o mesmo `token`. |
| `history_set_limit` | `limit` (10–10000) | `BackupStatus` | **Novo (S6).** Varreduras guardadas por projeto (padrão 500); as mais antigas saem. |
| `privacy_set`, `github_connect` | como antes | como antes | **Mudou (S6).** Ligar um recurso de rede pergunta num diálogo do sistema, com os hosts; com "não", erro `cancelled` e nada liga. Desligar não pergunta. |
| `update_install` | como antes | como antes | **Mudou (S6).** Depois de baixar e conferir a assinatura, o Rust pergunta num diálogo do sistema antes de instalar. |

- `BackupStatus` ganha `keychain_error: string | null` (S4: por que o chaveiro não foi usado; Configurações mostra "cópias de segurança sem chaveiro") e `history_limit`. Cada arquivo selado guarda qual chave o selou (`LPB2` + `s`/`f`), e os dois cofres abrem; `LPB1` da 0.3 tenta as duas chaves.
- **S5:** uma pasta passada por argumento ou pela segunda instância só é autorizada depois do sim num diálogo do sistema; antes disso não é varrida nem vai para o histórico. O evento `open-folder` continua o mesmo, mas só sai depois do sim.
- **S8:** `AppError` ganha `detail?: string` (o texto técnico, sem tradução, mostrado como "Detalhes" copiáveis) e o código `connect-cancelled`. Toda mensagem que não nasce com `Localized` é traduzida por uma tabela (`error.rs`, `KNOWN`) ou recebe a frase do seu código; um teste lê os `bail!`/`anyhow!` do crate e falha com um novo sem tradução. Outro confere que cada código tem estado em `edge.ts` e texto pt e en.
- Pasta de dados (S6): `0700`, e cada arquivo `0600`, no Linux e no macOS.
