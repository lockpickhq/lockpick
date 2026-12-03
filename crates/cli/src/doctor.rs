// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick doctor` (C10): what this install looks like and what could
//! get in the way, each line with what to do about it. Offline: nothing
//! leaves the machine.

use crate::install;
use crate::render::{brass, dim, green, paint, sev_style, t};
use lockpick_engine::{Lang, RuleSet, Severity};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    /// Works, but worth knowing.
    Warn,
    /// Something is broken.
    Fail,
}

#[derive(Debug)]
pub struct Check {
    pub status: Status,
    pub label: String,
    pub detail: String,
    /// What to do, when there is something to do.
    pub fix: Option<String>,
}

fn check(status: Status, label: String, detail: String, fix: Option<String>) -> Check {
    Check {
        status,
        label,
        detail,
        fix,
    }
}

/// What `doctor` looks at, gathered by the caller (tests pass their own).
pub struct Facts<'a> {
    pub exe: Option<PathBuf>,
    pub script_dir: Option<PathBuf>,
    pub copies: Vec<PathBuf>,
    pub folder: &'a Path,
    pub config: Option<Result<String, String>>,
    pub colors: bool,
    pub links: bool,
    /// `Some(enabled)` on Windows when the setting could be read.
    pub long_paths: Option<bool>,
    pub state_dir: Option<PathBuf>,
}

pub fn checks(f: &Facts, rules: &RuleSet, lang: Lang) -> Vec<Check> {
    let mut out = Vec::new();
    let method = f.exe.as_deref().map_or(install::Method::Unknown, |e| {
        install::method(e, f.script_dir.as_deref())
    });
    out.push(check(
        Status::Ok,
        "lockpick".into(),
        format!(
            "{} · {} · {}",
            lockpick_engine::VERSION,
            method.name(),
            f.exe
                .as_deref()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        ),
        method
            .update_command()
            .map(|c| t(lang, &format!("update: {c}"), &format!("atualizar: {c}")))
            .or_else(|| {
                (method == install::Method::Script).then(|| {
                    t(
                        lang,
                        "update: lockpick update",
                        "atualizar: lockpick update",
                    )
                })
            }),
    ));

    out.push(check(
        Status::Ok,
        t(lang, "Rules", "Regras"),
        t(
            lang,
            &format!(
                "{} built in · {} OSV advisories bundled",
                rules.rules.len(),
                lockpick_engine::bundled_advisories()
            ),
            &format!(
                "{} embutidas · {} alertas OSV incluídos",
                rules.rules.len(),
                lockpick_engine::bundled_advisories()
            ),
        ),
        Some(t(
            lang,
            "newer advisories: lockpick scan --osv-db <folder of OSV JSON>",
            "alertas mais novos: lockpick scan --osv-db <pasta de JSON do OSV>",
        )),
    ));

    out.push(match &f.config {
        None => check(
            Status::Ok,
            t(lang, "Config", "Config"),
            t(
                lang,
                &format!("no lockpick.toml in {}", f.folder.display()),
                &format!("sem lockpick.toml em {}", f.folder.display()),
            ),
            Some(t(lang, "create one: lockpick init", "criar: lockpick init")),
        ),
        Some(Ok(summary)) => check(
            Status::Ok,
            t(lang, "Config", "Config"),
            t(
                lang,
                &format!("valid · {summary}"),
                &format!("válida · {summary}"),
            ),
            None,
        ),
        Some(Err(e)) => check(Status::Fail, t(lang, "Config", "Config"), e.clone(), None),
    });

    out.push(match f.copies.len() {
        0 => check(
            Status::Warn,
            "PATH".into(),
            t(
                lang,
                "lockpick is not on the PATH",
                "o lockpick não está no PATH",
            ),
            Some(t(
                lang,
                "add the folder of this executable to PATH",
                "adicione a pasta deste executável ao PATH",
            )),
        ),
        1 => check(
            Status::Ok,
            "PATH".into(),
            f.copies[0].display().to_string(),
            None,
        ),
        n => {
            let list: Vec<String> = f
                .copies
                .iter()
                .map(|p| {
                    let m = install::method(p, f.script_dir.as_deref());
                    format!("{} ({})", p.display(), m.name())
                })
                .collect();
            check(
                Status::Warn,
                "PATH".into(),
                t(
                    lang,
                    &format!("{n} copies; the first one runs: {}", list.join(", ")),
                    &format!("{n} cópias; a primeira é a que roda: {}", list.join(", ")),
                ),
                Some(t(
                    lang,
                    "keep one: uninstall the others with the tool that installed them",
                    "fique com uma: desinstale as outras com a ferramenta que as instalou",
                )),
            )
        }
    });

    let yes_no = |b: bool| {
        if b {
            t(lang, "yes", "sim")
        } else {
            t(lang, "no", "não")
        }
    };
    out.push(check(
        Status::Ok,
        t(lang, "Terminal", "Terminal"),
        t(
            lang,
            &format!("colors {} · clickable file:line {}", yes_no(f.colors), yes_no(f.links)),
            &format!("cores {} · file:line clicável {}", yes_no(f.colors), yes_no(f.links)),
        ),
        (!f.links && f.colors).then(|| {
            t(
                lang,
                "force links with LOCKPICK_HYPERLINKS=1; open in your editor with LOCKPICK_EDITOR=cursor",
                "force links com LOCKPICK_HYPERLINKS=1; abra no editor com LOCKPICK_EDITOR=cursor",
            )
        }),
    ));

    if let Some(enabled) = f.long_paths {
        out.push(check(
            if enabled { Status::Ok } else { Status::Warn },
            t(lang, "Long paths", "Caminhos longos"),
            if enabled {
                t(lang, "enabled", "ativados")
            } else {
                t(
                    lang,
                    "off: files deeper than 260 characters (node_modules) cannot be read",
                    "desligados: arquivos com caminho acima de 260 caracteres (node_modules) não são lidos",
                )
            },
            (!enabled).then(|| {
                t(
                    lang,
                    "as admin: Set-ItemProperty HKLM:\\SYSTEM\\CurrentControlSet\\Control\\FileSystem LongPathsEnabled 1",
                    "como admin: Set-ItemProperty HKLM:\\SYSTEM\\CurrentControlSet\\Control\\FileSystem LongPathsEnabled 1",
                )
            }),
        ));
    }

    out.push(match &f.state_dir {
        None => check(
            Status::Warn,
            t(lang, "State folder", "Pasta de estado"),
            t(lang, "no home folder found", "pasta do usuário não encontrada"),
            Some(t(
                lang,
                "set LOCKPICK_STATE_DIR to keep score history",
                "defina LOCKPICK_STATE_DIR para guardar o histórico da nota",
            )),
        ),
        Some(d) => match writable(d) {
            Ok(()) => check(
                Status::Ok,
                t(lang, "State folder", "Pasta de estado"),
                t(
                    lang,
                    &format!("{} · writable", d.display()),
                    &format!("{} · gravável", d.display()),
                ),
                None,
            ),
            Err(e) => check(
                Status::Warn,
                t(lang, "State folder", "Pasta de estado"),
                format!("{} · {}", d.display(), crate::errors::io_kind(&e).get(lang)),
                Some(t(
                    lang,
                    "score deltas are off; fix the permission or set LOCKPICK_STATE_DIR",
                    "a variação da nota fica desligada; corrija a permissão ou defina LOCKPICK_STATE_DIR",
                )),
            ),
        },
    });
    out
}

/// Whether a file can be created in `dir` (creating `dir` if needed).
fn writable(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    tempfile::NamedTempFile::new_in(dir).map(drop)
}

/// `LongPathsEnabled`, read with the system `reg.exe` (by full path).
#[cfg(windows)]
pub fn long_paths() -> Option<bool> {
    let root = std::env::var_os("SystemRoot")?;
    let reg = PathBuf::from(root).join("System32").join("reg.exe");
    let o = std::process::Command::new(reg)
        .args([
            "query",
            r"HKLM\SYSTEM\CurrentControlSet\Control\FileSystem",
            "/v",
            "LongPathsEnabled",
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&o.stdout);
    let value = text.split_whitespace().last()?;
    Some(value == "0x1")
}

#[cfg(not(windows))]
pub fn long_paths() -> Option<bool> {
    None
}

pub fn render(checks: &[Check], lang: Lang) -> String {
    let mut out = String::new();
    crate::render::brand_line(&mut out, lang, "doctor");
    let _ = writeln!(out);
    for c in checks {
        let mark = match c.status {
            Status::Ok => paint(green(), "✓"),
            Status::Warn => paint(brass(), "!"),
            Status::Fail => paint(sev_style(Severity::Critical), "✗"),
        };
        let _ = writeln!(
            out,
            "  {mark} {}{}",
            paint(dim(), &format!("{:<18}", c.label)),
            crate::render::clean(&c.detail)
        );
        if let Some(fix) = &c.fix {
            let _ = writeln!(
                out,
                "    {:<18}{}",
                "",
                paint(dim(), &crate::render::clean(fix))
            );
        }
    }
    let _ = writeln!(out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(folder: &Path) -> Facts<'_> {
        Facts {
            exe: Some(PathBuf::from("/home/a/.cargo/bin/lockpick")),
            script_dir: None,
            copies: vec![PathBuf::from("/home/a/.cargo/bin/lockpick")],
            folder,
            config: None,
            colors: true,
            links: true,
            long_paths: None,
            state_dir: None,
        }
    }

    #[test]
    fn a_healthy_install() {
        let tmp = tempfile::tempdir().unwrap();
        let mut f = facts(tmp.path());
        f.state_dir = Some(tmp.path().join("state"));
        let c = checks(&f, lockpick_engine::builtin_rules(), Lang::En);
        assert!(c.iter().all(|c| c.status == Status::Ok), "{c:#?}");
        assert!(c[0].detail.contains("cargo"));
        assert_eq!(
            c[0].fix.as_deref(),
            Some("update: cargo install lockpick-cli --locked")
        );
    }

    #[test]
    fn flags_what_gets_in_the_way() {
        let tmp = tempfile::tempdir().unwrap();
        let mut f = facts(tmp.path());
        f.copies.push(PathBuf::from(
            "/usr/lib/node_modules/@lockpickhq/cli/lockpick",
        ));
        f.config = Some(Err("lockpick.toml:4:1 unknown field `disabel`".into()));
        f.long_paths = Some(false);
        let c = checks(&f, lockpick_engine::builtin_rules(), Lang::Pt);
        let by = |l: &str| c.iter().find(|c| c.label == l).unwrap();
        assert_eq!(by("PATH").status, Status::Warn);
        assert!(by("PATH").detail.contains("npm"), "{:?}", by("PATH"));
        assert_eq!(by("Config").status, Status::Fail);
        assert_eq!(by("Caminhos longos").status, Status::Warn);
        let text = render(&c, Lang::Pt);
        assert!(text.contains("2 cópias"), "{text}");
    }
}
