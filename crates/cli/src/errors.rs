// SPDX-License-Identifier: AGPL-3.0-only
//! Actionable errors (C12). Every error the CLI prints has a code
//! (`LP-E0xx`), a message in the chosen language, the next thing to try and
//! a link to its page in the docs. Text from the operating system (which
//! Windows writes in its own language) is never shown as is: an I/O error
//! is described by its kind, in our words, plus the raw OS error number.

use lockpick_engine::{Lang, L};
use std::fmt;
use std::path::Path;

/// Where each code is documented: `{DOCS}#lp-e001`.
pub const DOCS: &str = "https://getlockpick.com/docs/errors";

#[derive(Debug, Clone)]
pub struct CliError {
    pub code: &'static str,
    pub message: L,
    /// The next thing to try.
    pub hint: Option<L>,
    /// Technical detail (engine context, OS error number), not translated.
    pub detail: Option<String>,
    /// Process exit code: 2 for every error (1 is "findings", 0 is clean).
    pub exit: u8,
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.code, self.message.get(Lang::En))
    }
}

impl std::error::Error for CliError {}

fn shown(p: &Path) -> String {
    p.display().to_string()
}

impl CliError {
    fn new(code: &'static str, message: L) -> Self {
        CliError {
            code,
            message,
            hint: None,
            detail: None,
            exit: 2,
        }
    }

    fn hint(mut self, hint: L) -> Self {
        self.hint = Some(hint);
        self
    }

    fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn url(&self) -> String {
        format!("{DOCS}#{}", self.code.to_ascii_lowercase())
    }

    pub fn folder_not_found(path: &Path) -> Self {
        let p = shown(path);
        Self::new(
            "LP-E001",
            L::new(
                format!("There is no folder at {p}."),
                format!("Não existe pasta em {p}."),
            ),
        )
        .hint(L::new(
            "Check the path, or run it inside your app's folder: cd my-app && lockpick scan",
            "Confira o caminho, ou rode dentro da pasta do app: cd meu-app && lockpick scan",
        ))
    }

    pub fn not_a_folder(path: &Path) -> Self {
        let p = shown(path);
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(shown)
            .unwrap_or_else(|| ".".into());
        Self::new(
            "LP-E002",
            L::new(
                format!("{p} is a file; Lockpick scans a whole folder."),
                format!("{p} é um arquivo; o Lockpick varre uma pasta inteira."),
            ),
        )
        .hint(L::new(
            format!("Scan the folder that holds it: lockpick scan {parent}"),
            format!("Varra a pasta onde ele está: lockpick scan {parent}"),
        ))
    }

    pub fn no_permission(path: &Path, os: Option<i32>) -> Self {
        let p = shown(path);
        let e = Self::new(
            "LP-E003",
            L::new(
                format!("This system does not let Lockpick read {p}."),
                format!("O sistema não deixa o Lockpick ler {p}."),
            ),
        )
        .hint(L::new(
            "Check the folder's permissions, or copy the project somewhere you own.",
            "Confira as permissões da pasta, ou copie o projeto para uma pasta sua.",
        ));
        match os {
            Some(n) => e.detail(format!("os error {n}")),
            None => e,
        }
    }

    /// `known` are the valid ids, for the "did you mean" hint.
    pub fn unknown_rule<'a>(id: &str, known: impl IntoIterator<Item = &'a str>) -> Self {
        let e = Self::new(
            "LP-E004",
            L::new(
                format!("There is no rule {id}."),
                format!("Não existe a regra {id}."),
            ),
        );
        match did_you_mean(id, known) {
            Some(s) => e.hint(L::new(
                format!("Did you mean {s}? Every rule: lockpick rules"),
                format!("Você quis dizer {s}? Todas as regras: lockpick rules"),
            )),
            None => e.hint(L::new(
                "See every rule with: lockpick rules",
                "Veja todas as regras com: lockpick rules",
            )),
        }
    }

    pub fn unknown_language(value: &str) -> Self {
        Self::new(
            "LP-E005",
            L::new(
                format!("Unknown language {value:?}."),
                format!("Idioma desconhecido: {value:?}."),
            ),
        )
        .hint(L::new(
            "Use --lang en or --lang pt.",
            "Use --lang pt ou --lang en.",
        ))
    }

    /// C13. `found` is the app folder `path` sits in, when there is one.
    pub fn nothing_to_scan(path: &Path, found: Option<&str>) -> Self {
        let (en, pt) = if path == Path::new(".") {
            ("in this folder".to_string(), "nesta pasta".to_string())
        } else {
            let p = shown(path);
            (format!("in {p}"), format!("em {p}"))
        };
        let e = Self::new(
            "LP-E006",
            L::new(
                format!("Nothing to scan {en}: no app files (no package.json, SQL, .env or code)."),
                format!("Nada para varrer {pt}: não há arquivos de app (nem package.json, SQL, .env ou código)."),
            ),
        );
        match found {
            Some(sub) => e.hint(L::new(
                format!("This folder is inside an app; scan the app: lockpick scan {sub}"),
                format!("Esta pasta fica dentro de um app; varra o app: lockpick scan {sub}"),
            )),
            None => e.hint(L::new(
                "Run it in the folder that has your package.json, or pass --allow-empty.",
                "Rode na pasta que tem o package.json, ou passe --allow-empty.",
            )),
        }
    }

    pub fn cannot_write(path: &Path, err: &std::io::Error) -> Self {
        let p = shown(path);
        Self::new(
            "LP-E007",
            L::new(
                format!("Could not write {p}: {}.", io_kind(err).get(Lang::En)),
                format!("Não consegui gravar {p}: {}.", io_kind(err).get(Lang::Pt)),
            ),
        )
        .hint(L::new(
            "Check that the folder exists and that you may write there.",
            "Confira se a pasta existe e se você pode gravar nela.",
        ))
        .detail(os_detail(err))
    }

    pub fn fix_needs_confirmation() -> Self {
        Self::new(
            "LP-E008",
            L::new(
                "Not writing without your OK, and this is not a terminal, so Lockpick cannot ask.",
                "Não gravo sem o seu OK, e isto não é um terminal, então o Lockpick não consegue perguntar.",
            ),
        )
        .hint(L::new(
            "Review with lockpick fix --dry-run, then run it again with --yes (or --patch to answer patch by patch).",
            "Revise com lockpick fix --dry-run e rode de novo com --yes (ou --patch para responder patch a patch).",
        ))
    }

    pub fn fix_stale(detail: String) -> Self {
        Self::new(
            "LP-E009",
            L::new(
                "The project changed after the fix was planned, so nothing was written.",
                "O projeto mudou depois que a correção foi planejada, então nada foi gravado.",
            ),
        )
        .hint(L::new(
            "Run lockpick fix again to plan it on the current files.",
            "Rode lockpick fix de novo para planejar sobre os arquivos atuais.",
        ))
        .detail(detail)
    }

    pub fn fix_unsafe_path(detail: String) -> Self {
        Self::new(
            "LP-E010",
            L::new(
                "Refused to write: the path leaves the project or goes through a link.",
                "Gravação recusada: o caminho sai do projeto ou passa por um link.",
            ),
        )
        .hint(L::new(
            "Make the change by hand; Lockpick never writes outside the folder you scanned.",
            "Faça a mudança à mão; o Lockpick nunca grava fora da pasta varrida.",
        ))
        .detail(detail)
    }

    pub fn undo_edited(detail: String) -> Self {
        Self::new(
            "LP-E011",
            L::new(
                "Not undoing: files were edited after the fix, and undoing would lose that work.",
                "Não desfiz: arquivos foram editados depois da correção, e desfazer perderia esse trabalho.",
            ),
        )
        .hint(L::new(
            "Review with git diff and put the files back by hand.",
            "Revise com git diff e restaure os arquivos à mão.",
        ))
        .detail(detail)
    }

    pub fn fix_failed(detail: String) -> Self {
        Self::new(
            "LP-E012",
            L::new(
                "The fix was not applied; your files are as they were.",
                "A correção não foi aplicada; seus arquivos estão como estavam.",
            ),
        )
        .hint(L::new(
            "Run lockpick fix --dry-run to see the plan, and report it if it keeps failing.",
            "Rode lockpick fix --dry-run para ver o plano, e avise se continuar falhando.",
        ))
        .detail(detail)
    }

    /// A saved report that is missing, not JSON, or not `lockpick.report.v1`.
    pub fn cannot_read_report(path: &Path, detail: String) -> Self {
        let p = shown(path);
        Self::new(
            "LP-E013",
            L::new(
                format!("Could not read the report {p}."),
                format!("Não consegui ler o laudo {p}."),
            ),
        )
        .hint(L::new(
            "Pass a file written by lockpick scan --json (format lockpick.report.v1).",
            "Passe um arquivo gerado por lockpick scan --json (formato lockpick.report.v1).",
        ))
        .detail(detail)
    }

    /// `--format html|md|pdf` refused the branding, the date or the report.
    pub fn bad_document(detail: String) -> Self {
        Self::new(
            "LP-E014",
            L::new(
                "Could not build the report document.",
                "Não consegui montar o documento do laudo.",
            ),
        )
        .hint(L::new(
            "Check --agency and --client (up to 80 characters), --accent (#rrggbb), --logo (PNG, JPEG or SVG up to 512 KB) and --date (YYYY-MM-DD).",
            "Confira --agency e --client (até 80 caracteres), --accent (#rrggbb), --logo (PNG, JPEG ou SVG até 512 KB) e --date (AAAA-MM-DD).",
        ))
        .detail(detail)
    }

    /// `lockpick.toml` does not parse or names something that does not
    /// exist. `line` 0 means the file could not be read at all.
    pub fn invalid_config(
        path: &Path,
        line: usize,
        col: usize,
        message: String,
        hint: Option<String>,
    ) -> Self {
        let p = shown(path);
        let at = if line == 0 {
            p.clone()
        } else {
            format!("{p}:{line}:{col}")
        };
        let detail = match hint {
            Some(h) => format!("{at}: {message} ({h})"),
            None => format!("{at}: {message}"),
        };
        Self::new(
            "LP-E015",
            L::new(
                format!("The configuration in {p} is not valid."),
                format!("A configuração em {p} não é válida."),
            ),
        )
        .hint(L::new(
            format!(
                "Fix the line shown below; the format is at {}.",
                crate::config::SCHEMA_URL
            ),
            format!(
                "Corrija a linha indicada abaixo; o formato está em {}.",
                crate::config::SCHEMA_URL
            ),
        ))
        .detail(detail)
    }

    /// `lockpick ci` could not read the baseline it was given.
    pub fn baseline(what: &str, detail: String) -> Self {
        Self::new(
            "LP-E016",
            L::new(
                format!("Could not read the baseline {what}, so new findings cannot be told apart."),
                format!("Não consegui ler a base {what}, então não dá para separar os achados novos."),
            ),
        )
        .hint(L::new(
            "Pass a git ref that exists here (in CI, fetch with fetch-depth: 0) or a file from lockpick ci --write-baseline.",
            "Passe uma ref do git que exista aqui (na CI, busque com fetch-depth: 0) ou um arquivo de lockpick ci --write-baseline.",
        ))
        .detail(detail)
    }

    /// `lockpick update` did not replace this copy: the download or its
    /// signature check failed. The installed copy is unchanged.
    pub fn update_failed(detail: String) -> Self {
        Self::new(
            "LP-E017",
            L::new(
                "The update was not installed: it could not be downloaded or its signature did not check out. This copy is unchanged.",
                "A atualização não foi instalada: não deu para baixar ou a assinatura não conferiu. Esta cópia continua igual.",
            ),
        )
        .hint(L::new(
            "Try again later, or reinstall with the install script from https://getlockpick.com.",
            "Tente mais tarde, ou reinstale com o script de instalação de https://getlockpick.com.",
        ))
        .detail(detail)
    }

    /// `lockpick ui` (or `scan -i`) without a terminal to draw on.
    pub fn ui_needs_terminal() -> Self {
        Self::new(
            "LP-E018",
            L::new(
                "The interactive view needs a terminal, and this is not one.",
                "A tela interativa precisa de um terminal, e isto não é um.",
            ),
        )
        .hint(L::new(
            "Use lockpick scan for the report and lockpick fix --patch to fix patch by patch.",
            "Use lockpick scan para o laudo e lockpick fix --patch para corrigir patch a patch.",
        ))
    }

    /// `lockpick db update` did not install the advisory base: the download
    /// failed, its signature did not verify, or it is older than the one
    /// installed. The installed base is unchanged.
    pub fn db_update_failed(detail: String) -> Self {
        Self::new(
            "LP-E019",
            L::new(
                "The advisory base was not installed: it could not be downloaded, its signature did not check out, or it is older than the one you have. Scans keep using the current base.",
                "A base de alertas não foi instalada: não deu para baixar, a assinatura não conferiu ou ela é mais velha que a sua. As varreduras continuam com a base atual.",
            ),
        )
        .hint(L::new(
            "Try again in a few minutes (a new base may be being published). If it keeps failing, report it: https://github.com/lockpickhq/lockpick/issues",
            "Tente de novo em alguns minutos (uma base nova pode estar sendo publicada). Se continuar, avise: https://github.com/lockpickhq/lockpick/issues",
        ))
        .detail(detail)
    }

    /// `lockpick scan --git-history` could not read the history: the folder
    /// is not in a git repository, git is missing, or git failed.
    pub fn git_history_failed(detail: String) -> Self {
        Self::new(
            "LP-E020",
            L::new(
                "The git history could not be read: this folder is not inside a git repository, or git is not installed.",
                "Não deu para ler o histórico do git: esta pasta não está dentro de um repositório git, ou o git não está instalado.",
            ),
        )
        .hint(L::new(
            "Run it from the repository (git status should work there), or scan without --git-history.",
            "Rode dentro do repositório (o git status precisa funcionar ali), ou varra sem --git-history.",
        ))
        .detail(detail)
    }

    pub fn unexpected(detail: String) -> Self {
        Self::new(
            "LP-E099",
            L::new("Something went wrong.", "Algo deu errado."),
        )
        .hint(L::new(
            "Please report it: https://github.com/lockpickhq/lockpick/issues",
            "Por favor, avise: https://github.com/lockpickhq/lockpick/issues",
        ))
        .detail(detail)
    }
}

/// An I/O error's kind in our words (the OS text may be in another language).
pub fn io_kind(e: &std::io::Error) -> L {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::NotFound => L::new("not found", "não encontrado"),
        K::PermissionDenied => L::new("permission denied", "permissão negada"),
        K::AlreadyExists => L::new("already exists", "já existe"),
        K::InvalidData => L::new("not valid text", "não é texto válido"),
        _ => L::new("input/output error", "erro de entrada/saída"),
    }
}

fn os_detail(e: &std::io::Error) -> String {
    match e.raw_os_error() {
        Some(n) => format!("os error {n}"),
        None => format!("{:?}", e.kind()),
    }
}

/// The engine's context chain, with every I/O error replaced by its kind
/// (English, like the rest of the detail) and OS error number.
fn chain_detail(err: &anyhow::Error) -> String {
    err.chain()
        .map(|c| match c.downcast_ref::<std::io::Error>() {
            Some(io) => format!("{} ({})", io_kind(io).get(Lang::En), os_detail(io)),
            None => c.to_string(),
        })
        .collect::<Vec<_>>()
        .join(": ")
}

/// Classifies an error from the engine or the standard library.
pub fn classify(err: &anyhow::Error) -> CliError {
    if let Some(e) = err.downcast_ref::<CliError>() {
        return e.clone();
    }
    let detail = chain_detail(err);
    let text = err
        .chain()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(": ");
    if text.contains(lockpick_engine::fix::PENDING_MESSAGE) {
        CliError::fix_failed(detail).hint(L::new(
            "Run lockpick fix --recover to see what it puts back and confirm it, then fix again.",
            "Rode lockpick fix --recover para ver o que ele restaura e confirmar, depois corrija de novo.",
        ))
    } else if text.contains("edited after the fix") {
        CliError::undo_edited(detail)
    } else if text.contains("changed since") {
        CliError::fix_stale(detail)
    } else if text.contains("refusing") {
        CliError::fix_unsafe_path(detail)
    } else if text.contains("fix") {
        CliError::fix_failed(detail)
    } else {
        CliError::unexpected(detail)
    }
}

/// Edit distance, for "did you mean".
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != *cb);
            cur.push(sub.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// The closest known id, if it is close enough to be a typo. Accepts a
/// missing `LP-` prefix (`supa-001`) and any case.
pub fn did_you_mean<'a>(input: &str, known: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let want = input.trim().to_ascii_uppercase();
    let want = if want.starts_with("LP-") {
        want
    } else {
        format!("LP-{want}")
    };
    known
        .into_iter()
        .map(|k| (distance(&want, &k.to_ascii_uppercase()), k))
        .filter(|(d, _)| *d <= 3)
        .min_by_key(|(d, k)| (*d, k.len()))
        .map(|(_, k)| k.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The codes, in order, with a short name: the table of the docs page.
    const CATALOG: &[(&str, &str)] = &[
        ("LP-E001", "folder-not-found"),
        ("LP-E002", "not-a-folder"),
        ("LP-E003", "no-permission"),
        ("LP-E004", "unknown-rule"),
        ("LP-E005", "unknown-language"),
        ("LP-E006", "nothing-to-scan"),
        ("LP-E007", "cannot-write-output"),
        ("LP-E008", "fix-needs-confirmation"),
        ("LP-E009", "fix-stale"),
        ("LP-E010", "fix-unsafe-path"),
        ("LP-E011", "undo-edited"),
        ("LP-E012", "fix-failed"),
        ("LP-E013", "cannot-read-report"),
        ("LP-E014", "bad-document"),
        ("LP-E015", "invalid-config"),
        ("LP-E016", "baseline-unavailable"),
        ("LP-E017", "update-failed"),
        ("LP-E018", "ui-needs-terminal"),
        ("LP-E019", "db-update-failed"),
        ("LP-E020", "git-history-failed"),
        ("LP-E099", "unexpected"),
    ];

    const IDS: [&str; 4] = ["LP-SUPA-001", "LP-SUPA-002", "LP-SEC-009", "LP-STRIPE-001"];

    #[test]
    fn suggests_close_rule_ids() {
        assert_eq!(
            did_you_mean("LP-SUPA-01", IDS).as_deref(),
            Some("LP-SUPA-001")
        );
        assert_eq!(
            did_you_mean("supa-001", IDS).as_deref(),
            Some("LP-SUPA-001")
        );
        assert_eq!(
            did_you_mean("lp-sec-09", IDS).as_deref(),
            Some("LP-SEC-009")
        );
        assert_eq!(
            did_you_mean("LP-STRIP-001", IDS).as_deref(),
            Some("LP-STRIPE-001")
        );
        assert_eq!(did_you_mean("hello-world", IDS), None);
    }

    #[test]
    fn every_code_is_unique_and_has_a_constructor() {
        let p = Path::new("x");
        let io = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let made = [
            CliError::folder_not_found(p),
            CliError::not_a_folder(p),
            CliError::no_permission(p, Some(5)),
            CliError::unknown_rule("x", IDS),
            CliError::unknown_language("xx"),
            CliError::nothing_to_scan(p, None),
            CliError::cannot_write(p, &io),
            CliError::fix_needs_confirmation(),
            CliError::fix_stale(String::new()),
            CliError::fix_unsafe_path(String::new()),
            CliError::undo_edited(String::new()),
            CliError::fix_failed(String::new()),
            CliError::cannot_read_report(p, String::new()),
            CliError::bad_document(String::new()),
            CliError::invalid_config(p, 1, 1, String::new(), None),
            CliError::baseline("x", String::new()),
            CliError::update_failed(String::new()),
            CliError::ui_needs_terminal(),
            CliError::db_update_failed(String::new()),
            CliError::git_history_failed(String::new()),
            CliError::unexpected(String::new()),
        ];
        let codes: Vec<&str> = made.iter().map(|e| e.code).collect();
        let catalog: Vec<&str> = CATALOG.iter().map(|(c, _)| *c).collect();
        assert_eq!(codes, catalog);
        for e in &made {
            // Both languages are written, and differ (nothing left untranslated).
            assert!(!e.message.get(Lang::En).is_empty(), "{}", e.code);
            assert_ne!(
                e.message.get(Lang::En),
                e.message.get(Lang::Pt),
                "{}",
                e.code
            );
            let hint = e.hint.as_ref().expect("every error says what to do next");
            assert_ne!(hint.get(Lang::En), hint.get(Lang::Pt), "{}", e.code);
            assert_eq!(e.exit, 2);
            assert!(e.url().ends_with(&e.code.to_ascii_lowercase()));
        }
    }

    #[test]
    fn os_text_never_reaches_the_message() {
        // Windows would print "Acesso negado." here, in the system language.
        let io = std::io::Error::from_raw_os_error(5);
        let e = CliError::cannot_write(Path::new("out.json"), &io);
        assert_eq!(e.detail.as_deref(), Some("os error 5"));
        let err = anyhow::Error::new(io).context("writing app/route.ts while applying the fix");
        let c = classify(&err);
        assert_eq!(c.code, "LP-E012");
        let d = c.detail.unwrap();
        assert!(d.contains("os error 5"), "{d}");
        assert!(d.starts_with("writing app/route.ts"), "{d}");
    }

    #[test]
    fn engine_errors_map_to_codes() {
        let e = |m: &'static str| classify(&anyhow::anyhow!(m)).code;
        assert_eq!(
            e("app/x.ts changed since the fix was planned; run it again"),
            "LP-E009"
        );
        assert_eq!(
            e("refusing a path outside the project: \"../x\""),
            "LP-E010"
        );
        assert_eq!(
            e("these files were edited after the fix, so undoing it could lose your work: a"),
            "LP-E011"
        );
        assert_eq!(e("database exploded"), "LP-E099");
    }
}
