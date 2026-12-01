# ADR 0001: interfaces da v0.2 (laudo, fix em lote, progresso)

- **Status:** aceito para a fase 1 (Fundação). Mudanças depois disto: PR que edita este arquivo, revisado pelo Motor-núcleo.
- **Dono:** Motor-núcleo (`crates/engine/src/{scan,project,fix,model,output,lib}.rs`, `crates/engine/build.rs`, `crates/report-schema/**`).
- **Quem segue:** CLI, Desktop-UI, Desktop-Rust, Laudo, Agentes (MCP/Action), Fix-lote, Attest, nuvem.

Este documento fecha as três interfaces entre as frentes: **o laudo** (o JSON que sai do motor), **a API do motor para correção em lote** e **o progresso**. A regra é simples: quem consome o laudo lê o schema v1; quem grava no disco usa só a API de transação do motor.

---

## 1. Laudo: `lockpick.report.v1`

### 1.1 Onde mora

| Coisa | Lugar |
|---|---|
| Tipos Rust (serde) | crate `lockpick-report-schema` (`crates/report-schema`) |
| JSON Schema (draft 2020-12) | `crates/report-schema/schema/report.v1.json`, publicado em `https://getlockpick.com/schema/report.v1.json` |
| Gerador | `lockpick_engine::output::to_report(&Report, &RuleSet, Lang) -> report_schema::Report` (e `to_json`, que serializa isso) |
| Exemplos de compatibilidade | `crates/report-schema/tests/fixtures/*.json` |

O crate de schema **não depende do motor** (só `serde`): a nuvem, a Action e o renderizador do laudo podem ler um laudo sem puxar tree-sitter.

### 1.2 Regras de versão

- O campo `schema` é sempre `"lockpick.report.v1"`. Ele só muda para `v2` se algum campo **sair** ou **mudar de sentido**.
- Dentro da v1, toda mudança é **aditiva**: campo novo é opcional (ou tem padrão) e quem lê **ignora campos que não conhece** (os tipos Rust não usam `deny_unknown_fields`).
- Valores de enum novos (uma categoria nova, um motivo de arquivo pulado novo) também são aditivos: o leitor trata o desconhecido como `other`.
- Um teste no crate confere que o schema publicado é exatamente o gerado pelos tipos, e que todos os fixtures antigos continuam sendo lidos.

### 1.3 Forma

```jsonc
{
  "schema": "lockpick.report.v1",
  "tool": { "name": "lockpick", "version": "0.2.0", "rules": "9f2c…" },  // rules = hash do conjunto de regras embutido
  "lang": "pt",                       // língua dos textos (title, explain, …)
  "root": "C:/Users/ana/meu-app",     // como o usuário passou, já normalizado com "/"
  "status": "ok",                     // "ok" | "empty" (pasta sem projeto: sem nota) — M-Q2
  "project": {
    "detected": true,
    "markers": ["package.json", "supabase/config.toml"]   // por que achamos que é um projeto
  },
  "stats": {
    "files_scanned": 15, "files_skipped": 1, "rules_run": 24, "duration_ms": 84,
    "sql_files": 3, "tables": 6, "packages": 412, "secret_rules": 9, "code_rules": 15
  },
  "skipped": [                        // M-Q3: nunca falhar por um arquivo; dizer qual e por quê
    { "path": "assets/dump.json", "reason": "too-large" }
  ],
  "score": {                          // null quando status = "empty"
    "overall": 41, "grade": "D",
    "categories": [
      { "id": "data", "score": 12, "tenths": 121, "grade": "F", "findings": 3, "worst": "critical" },
      { "id": "secrets", "score": 58, "tenths": 583, "grade": "D", "findings": 4, "worst": "critical" }
      // só as categorias com regra rodando; ordem fixa (ver 1.5)
    ]
  },
  "summary": {                        // contagem única (C1): todos os números saem daqui
    "findings": 21,                   // locais (= findings.length)
    "groups": 16,                     // problemas distintos = grupos por regra
    "by_severity": { "critical": 11, "high": 6, "medium": 2, "low": 2, "info": 0 },  // soma = findings
    "fixable": 8                      // locais com correção automática
  },
  "groups": [                         // achados agrupados por regra (a saída nova da CLI usa isto)
    { "rule_id": "LP-SEC-009", "severity": "critical", "category": "secrets", "title": "…",
      "count": 5, "fingerprints": ["…", "…"] }
  ],
  "findings": [
    {
      "fingerprint": "3f1a9c…",       // 32 hex, estável (ver 1.4)
      "rule_id": "LP-SEC-009",
      "severity": "critical",
      "confidence": "high",
      "category": "secrets",          // categoria de nota (1.5), não a stack
      "title": "Segredo guardado numa variável pública: VITE_OPENAI_KEY …",
      "file": "src/lib/ai.ts", "line": 3, "column": 17,
      "snippet": [ { "line": 2, "text": "…", "highlight": false }, … ],  // segredos já mascarados
      "evidence": "…" ,               // opcional
      "client_exposed": true,
      "explain": "…", "attack": "…", "fix": "…",
      "autofix": "public-env-rename", // opcional
      "references": ["https://…"]
    }
  ]
}
```

Notas:
- **Ordem** de `findings`: gravidade desc, regra, arquivo, linha, coluna. É determinística: o mesmo projeto gera o mesmo laudo, byte a byte, a menos de `duration_ms`.
- `root` é o único caminho absoluto. Quem publica o laudo fora da máquina (Action, nuvem, selo) deve trocar `root` por `"."`; o motor oferece `Report::redact_root()`.
- `meta` interno dos achados (offsets usados pelos fixers) **não** entra no laudo.

### 1.4 Fingerprint estável (M-Q1)

`fingerprint = hex(sha256("lockpick-fp-v2\0" + rule_id + "\0" + file + "\0" + âncora + "\0" + ocorrência))[..32]`

- **Âncora semântica**, nesta ordem: `meta.anchor` se o detector definir; senão as chaves de identidade que existirem (`schema`, `table`, `policy`, `view`, `package`, `advisory`, `var`); senão a linha marcada **normalizada** (espaços colapsados, segredos mascarados).
- **Ocorrência**: índice entre os achados com a mesma regra + arquivo + âncora, em ordem de posição. Duas linhas idênticas no mesmo arquivo não colidem.
- **Não entra**: número de linha, coluna, offset, gravidade, texto da mensagem, versão do motor.
- Garantia testada: inserir 10 linhas acima não muda nenhum fingerprint; mudar só a gravidade de uma regra também não.
- O valor de um segredo **nunca** entra no hash (a linha é mascarada antes), para o fingerprint não servir de oráculo para adivinhar a chave.
- SARIF: `partialFingerprints["lockpick/v2"]`.
- Baseline (C5), comparar (D7), vigilância (D19) e selo (§ 3.4) usam **só** o fingerprint.

### 1.5 Nota por categoria (§ 3.6)

Categorias, em ordem fixa: `data` (RLS/policies/regras de banco), `secrets`, `auth` (rotas e auth), `payments`, `dependencies`, `config`, `ai-cost`, `privacy` (LGPD), `other`.

- A regra declara a categoria de nota no campo `category`. Enquanto o formato v2 das regras (M-R1) não chega, o motor mapeia os valores antigos: `supabase`/`firebase` → `data`, `nextjs` → `auth`, `secrets`, `payments`, `dependencies`, `config` iguais.
- Cada categoria: penalidade `P = Σ peso(g) × log2(1 + n_g)` sobre as gravidades `g` presentes (`n_g` achados daquela gravidade na categoria; pesos crítico 60, alto 30, médio 12, baixo 4, info 0) e nota `100 × 40 / (40 + P)`, publicada inteira em `score` e em décimos em `tenths` (0–1000). É **logarítmica** (o 1º crítico pesa muito, o 10º pouco a mais) e **nunca satura em 0** (um crítico sozinho = 40, um alto = 57, um médio = 77, um baixo = 91). Corrigir sempre move a nota: o `score` inteiro sobe a cada fix enquanto há até 5 achados da mesma gravidade, e o `tenths` sobe até 25 (testado). Quem mostra delta ("Dados 12 → 58") usa `tenths` quando o inteiro não mudou.
- Nota geral: média ponderada das categorias que têm pelo menos uma regra rodando (`data` e `secrets` pesam 2, o resto 1), **com teto** na pior categoria + 25.
- Pasta sem projeto: `status = "empty"`, `score = null`. Nunca "A+ 100/100" para pasta vazia.
- Letra: A+ ≥ 97, A ≥ 90, B ≥ 75, C ≥ 60, D ≥ 40, F < 40 (igual à v0.1).
- `Report::score()` (Rust) continua existindo e devolve a nota geral; `Report::scorecard()` devolve tudo.

### 1.6 Pasta vazia e arquivos pulados (M-Q2, M-Q3)

- O motor considera "projeto" uma pasta com pelo menos um marcador (`package.json`, `deno.json`, `supabase/`, `firebase.json`, `*.sql`, `requirements.txt`/`pyproject.toml`, `.env*`, ou qualquer arquivo de código que a regra lê). Sem nenhum: `status = "empty"`. A CLI (C13) decide o exit code.
- Arquivo que não dá para ler **não derruba a varredura**: vai para `skipped` com `reason` em `too-large | not-utf8-name | unreadable | path-too-long | walk-error`. Conteúdo não UTF-8 é varrido com substituição, mas marcado e **nunca corrigido** (os fixers recusam).
- No Windows o motor lê pelo caminho canônico `\\?\`, então caminhos > 260 caracteres funcionam.

---

## 2. API do motor para correção (lote + transação)

Tudo em `lockpick_engine::fix`. A CLI, o desktop e o MCP **não gravam arquivo de projeto por conta própria**: chamam isto.

```rust
// 1. Planejar: lote = várias regras ou uma seleção de achados.
pub struct Selection { pub rules: Vec<String>, pub fingerprints: Vec<String> } // vazio = tudo o que tem fix
pub fn plan(root: &Path, report: &Report, only_rules: &[String]) -> Result<FixPlan>;      // já existia
pub fn plan_selection(root: &Path, report: &Report, sel: &Selection) -> Result<FixPlan>;

pub struct FixPlan {
    pub patches: Vec<Patch>,        // um por arquivo; Patch { file, before, after, rules }
    pub notes: Vec<Note>,           // o que só o usuário faz (trocar a chave…)
    pub targeted: Vec<String>,      // fingerprints que o plano promete fechar
    pub conflicts: Vec<Conflict>,   // duas regras no mesmo trecho: o plano não aplica sem resolver
}
impl FixPlan {
    pub fn token(&self) -> String;  // sha256 de (arquivo, antes, depois) de todos os patches: UM token cobre a seleção
    pub fn check(&self, root: &Path) -> Result<()>;            // caminho seguro + arquivo não mudou + UTF-8
    pub fn apply(&self, root: &Path) -> Result<()>;            // transacional (abaixo)
    pub fn apply_with_backup(&self, root: &Path) -> Result<String>;
    pub fn apply_tx(&self, root: &Path, opts: &ApplyOptions, progress: &(dyn Fn(FixProgress) + Sync)) -> Result<Applied>;
}
pub struct ApplyOptions { pub expected_token: Option<String>, pub backup: bool }
pub struct Applied { pub tx_id: String, pub backup_id: Option<String>, pub files: Vec<String> }

// 2. Verificar sem tocar o disco (já existia).
pub fn verify(root: &Path, before: &Report, plan: &FixPlan, opts: &ScanOptions) -> Result<Verification>;

// 3. Recuperar depois de crash.
pub fn pending(root: &Path) -> Result<Vec<String>>;          // ids de transações interrompidas
pub fn recover(root: &Path) -> Result<Vec<Recovered>>;       // desfaz cada uma
pub fn undo(root: &Path) -> Result<Option<(String, Vec<String>)>>; // já existia
```

**Transação (S11)**, como `apply_tx` grava:
1. Recupera transações pendentes (`recover`) antes de tudo; se a recuperação achou arquivo editado pelo usuário, recusa e lista os arquivos.
2. Se `expected_token` veio e difere de `token()`, recusa (o usuário revisou outra coisa). Depois `check()`: sem `conflicts`, caminho seguro, UTF-8, arquivo igual byte a byte ao planejado.
3. Grava o **diário** `.lockpick/tx/<id>.json` (`state: "pending"`, conteúdo anterior de cada arquivo, hash do novo) com `fsync` do arquivo e da pasta. `.lockpick/` tem `.gitignore` com `*`.
4. Escreve **todos** os temporários (mesma pasta do alvo, `create_new`, `fsync`). Falhou aqui: apaga os temporários e o diário; o projeto não mudou.
5. `rename` de cada temporário sobre o alvo, depois `fsync` das pastas. Falhou no meio: desfaz os já trocados a partir do diário.
6. Apaga o diário (ponto de commit). Se `backup`, o backup de `undo` foi gravado no passo 3 e é apagado junto se a transação for desfeita (o `undo` nunca aponta para um fix que não aconteceu).

No Windows o `fsync` de pasta não existe (o NTFS registra a troca de entrada sozinho); nos outros sistemas é feito. `apply()` e `apply_with_backup()` passam a usar `apply_tx` por dentro. Teste de kill: um processo filho sai no meio dos `rename` (sem desfazer nada) e o pai confere que `pending()` acha o diário e `recover()` deixa o projeto como antes.

**Recuperação:** para cada diário pendente, arquivo por arquivo: se está com o conteúdo novo, volta o antigo (ou apaga, se o fix o criou); se está com o antigo, nada; se é **outra coisa** (o usuário editou), não mexe e informa em `Recovered.conflicts`. Temporários órfãos são apagados. O desktop chama `pending()` ao abrir um projeto e oferece a recuperação; `apply_tx` chama `recover()` sozinho.

**Preserva:** CRLF/LF, BOM, permissões e bit executável. Arquivo não UTF-8: o `check()` recusa com mensagem clara.

**Conflito (fase 1):** cada fixer vê o resultado do anterior, então o plano é coerente; há `Conflict` quando uma regra reescreve linhas que outra regra já tinha mudado (o mapa de linhas acompanha inserções acima). Nos exemplos isso não acontece; quando acontece, o fix é feito uma regra por vez.

**Fase 3 (Fix-lote) recebe** `crates/engine/src/fix/` (já é pasta: `mod.rs` com fixers e plano, `tx.rs` com a transação) e acrescenta: prévia por bloco (`Patch::hunks()`, aceitar/rejeitar), detecção de conflito por trecho mais fina e o `FixProgress` dos testes do app. A forma acima não muda.

---

## 3. Progresso

```rust
// Varredura (igual à v0.1; os arquivos pulados vêm no laudo, em `skipped`, não no progresso):
pub enum Progress { Reading, Read { files }, Files { done, total }, Analyzer { rule_id, name, done, total }, Finishing }
// Correção:
pub enum FixProgress { Checking, Journal, Staging { done, total }, Committing { done, total }, Committed, RolledBack { reason } }
```

- Os dois serializam como `{"stage": "kebab-case", …}` (serde `tag = "stage"`), prontos para IPC do Tauri e para o MCP.
- O callback pode rodar em threads do rayon e é limitado a ~1 % por etapa; quem desenha a barra não deve assumir ordem entre `Analyzer`s.
- Só eventos de trabalho real (o *shimmer* honesto do D15 depende disso).

---

## 4. Tokens de design

Ficam com o agente **Design** (`packages/tokens/**`, D12). Este ADR só fixa a fronteira: o motor e o laudo **não** carregam cor nem tipo; o laudo leva `severity` e `category`, e quem renderiza mapeia para os tokens `--lp-sev-<severity>` e `--lp-cat-<category>` com os mesmos ids das seções 1.3 e 1.5.

---

## 5. Decisões e alternativas

- **Regras pré-compiladas (C16):** o `build.rs` lê o YAML, valida tudo (schema com `deny_unknown_fields`, ids, os dois idiomas, cada regex e glob compilam) e embute o resultado já validado. O `serde_yaml` sai do binário (S2) e fica só como dependência de build. As queries tree-sitter e as regex são compiladas **de forma preguiçosa** na primeira vez em que uma linguagem/regra é usada; `lockpick rules` não compila nenhuma. Formato embutido: JSON compacto, não postcard: o formato das regras usa enum com `tag` e `flatten` do serde, que formatos posicionais como postcard não suportam, e ler 24 regras em JSON leva bem menos de 1 ms (o custo medido estava em compilar regex e queries).
- **Fingerprint com SHA-256 truncado** em vez do FNV da v0.1: o fingerprint vai para baseline público e SARIF, então precisa resistir a colisão provocada.
- **Laudo monolíngue** (`lang`): o laudo é um documento; o desktop continua guardando o `Report` interno bilíngue e gera o laudo na língua escolhida.
