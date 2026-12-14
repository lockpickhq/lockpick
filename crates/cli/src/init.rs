// SPDX-License-Identifier: AGPL-3.0-only
//! `lockpick init` (C3): looks at the project, writes a `lockpick.toml`
//! that says what it found, and on request a `.lockpickignore` and a GitHub
//! workflow. Idempotent: an existing file is never overwritten, so running
//! it twice changes nothing.

use anyhow::{Context, Result};
use lockpick_engine::Lang;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

/// What the project is built with, as far as its files say.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Stack {
    /// Display names, in a fixed order.
    pub parts: Vec<&'static str>,
}

/// npm packages and files that name a stack, in display order.
const PACKAGES: &[(&str, &str)] = &[
    ("next", "Next.js"),
    ("nuxt", "Nuxt"),
    ("@sveltejs/kit", "SvelteKit"),
    ("@remix-run/node", "Remix"),
    ("@tanstack/react-start", "TanStack Start"),
    ("expo", "Expo"),
    ("vite", "Vite"),
    ("@supabase/supabase-js", "Supabase"),
    ("firebase", "Firebase"),
    ("firebase-admin", "Firebase"),
    ("stripe", "Stripe"),
    ("@prisma/client", "Prisma"),
    ("drizzle-orm", "Drizzle"),
    ("@clerk/nextjs", "Clerk"),
    ("next-auth", "Auth.js"),
    ("openai", "OpenAI"),
    ("@anthropic-ai/sdk", "Anthropic"),
    ("@google/generative-ai", "Gemini"),
];

const FILES: &[(&str, &str)] = &[
    ("supabase", "Supabase"),
    ("firebase.json", "Firebase"),
    ("firestore.rules", "Firebase"),
    ("prisma/schema.prisma", "Prisma"),
    ("vercel.json", "Vercel"),
    ("netlify.toml", "Netlify"),
    ("wrangler.toml", "Cloudflare"),
    ("wrangler.json", "Cloudflare"),
];

pub fn detect(root: &Path) -> Stack {
    let mut found: BTreeSet<&'static str> = BTreeSet::new();
    if let Ok(text) = std::fs::read_to_string(root.join("package.json")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            for key in ["dependencies", "devDependencies"] {
                if let Some(deps) = v[key].as_object() {
                    for (pkg, name) in PACKAGES {
                        if deps.contains_key(*pkg) {
                            found.insert(name);
                        }
                    }
                }
            }
        }
    }
    for (file, name) in FILES {
        if root.join(file).exists() {
            found.insert(name);
        }
    }
    // Display order: frameworks first, as listed above.
    let order: Vec<&'static str> = PACKAGES.iter().chain(FILES).map(|(_, n)| *n).collect();
    let mut parts: Vec<&'static str> = Vec::new();
    for n in order {
        if found.contains(n) && !parts.contains(&n) {
            parts.push(n);
        }
    }
    Stack { parts }
}

/// The `lockpick.toml` written for a project.
pub fn config_text(stack: &Stack, lang: Lang) -> String {
    let detected = if stack.parts.is_empty() {
        match lang {
            Lang::En => "nothing specific".to_string(),
            Lang::Pt => "nada específico".to_string(),
        }
    } else {
        stack.parts.join(", ")
    };
    let (head, rules, paths, ci, exc) = match lang {
        Lang::En => (
            format!("# Lockpick settings. Detected: {detected}.\n# Every option: {}", crate::config::SCHEMA_URL),
            "# Turn rules off or change their severity (lockpick rules lists them).\n# Whatever is turned off here is shown at the top of every report.",
            "# Findings in these files are not reported (globs). To skip reading\n# files at all, list them in .lockpickignore.",
            "# `lockpick ci` reports only what is new compared with this baseline:\n# a git ref, or a file written by `lockpick ci --write-baseline`.",
            "# Accept one finding for a while, with a reason. It is listed at the top of\n# every report and comes back the day after `expires`.\n# [[exceptions]]\n# rule = \"LP-CFG-004\"\n# path = \"api/legacy/**\"\n# reason = \"internal tool, behind the VPN until the migration\"\n# expires = \"2027-03-01\"",
        ),
        Lang::Pt => (
            format!("# Configuração do Lockpick. Detectado: {detected}.\n# Todas as opções: {}", crate::config::SCHEMA_URL),
            "# Desligue regras ou mude a gravidade (lockpick rules lista todas).\n# O que for desligado aqui aparece no topo de todo laudo.",
            "# Achados nestes arquivos não entram no laudo (globs). Para nem ler os\n# arquivos, liste-os no .lockpickignore.",
            "# `lockpick ci` mostra só o que é novo em relação a esta base:\n# uma ref do git, ou um arquivo gravado por `lockpick ci --write-baseline`.",
            "# Aceite um achado por um tempo, com motivo. Ele aparece no topo de todo\n# laudo e volta no dia seguinte a `expires`.\n# [[exceptions]]\n# rule = \"LP-CFG-004\"\n# path = \"api/legacy/**\"\n# reason = \"ferramenta interna, atrás da VPN até a migração\"\n# expires = \"2027-03-01\"",
        ),
    };
    format!(
        "#:schema {url}\n{head}\n\nlang = \"{lang}\"\nfail-on = \"high\"\n\n[rules]\n{rules}\ndisable = []\n# severity = {{ \"LP-CFG-001\" = \"medium\" }}\n\n[paths]\n{paths}\nignore = []\n\n[ci]\n{ci}\n# baseline = \"origin/main\"\n\n{exc}\n",
        url = crate::config::SCHEMA_URL,
    )
}

pub fn ignore_text(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "# Files Lockpick does not read, in .gitignore syntax. Lockpick already\n# skips what .gitignore lists, node_modules and build output.\ncoverage/\n",
        Lang::Pt => "# Arquivos que o Lockpick não lê, na sintaxe do .gitignore. O Lockpick já\n# pula o que está no .gitignore, node_modules e a saída do build.\ncoverage/\n",
    }
}

/// Lockpick's official GitHub Action, pinned to the commit of its `v1` tag.
/// It downloads the release from lockpickhq/lockpick-releases, where every
/// release tag publishes the binaries, and runs it only after checking the
/// Sigstore signature and the SHA-256. Not `npx @lockpickhq/cli`: npm can lag
/// behind or miss a release (it stopped at 0.1.2 while the binaries went on
/// to 0.3.1), and the workflow then asks for a version that is not there.
pub const ACTION: &str = "lockpickhq/lockpick-action@b4e40507737dad98c8e659aad57622d3f3f4d12c # v1";

/// A GitHub workflow that runs `lockpick ci` on every pull request, with
/// every action pinned to a commit, read-only permissions and this binary's
/// version of lockpick.
pub fn workflow_text() -> String {
    format!(
        "# Runs Lockpick on every pull request; fails only on new findings.\n\
name: lockpick\n\
\n\
on:\n  pull_request:\n  push:\n    branches: [main]\n\
\n\
permissions:\n  contents: read\n\
\n\
jobs:\n  lockpick:\n    runs-on: ubuntu-latest\n    steps:\n\
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1\n        with:\n          persist-credentials: false\n          fetch-depth: 0\n\
      - name: lockpick ci\n        uses: {ACTION}\n        with:\n          version: \"{version}\"\n          baseline: \"origin/${{{{ github.base_ref || 'main' }}}}\"\n          sarif: \"false\"\n          comment: \"false\"\n",
        version = lockpick_engine::VERSION
    )
}

/// What `init` did with one file.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Wrote(PathBuf),
    /// Already there: left as it was.
    Kept(PathBuf),
}

/// Creates `root/rel` with `text` unless something is already there. The
/// file is created exclusively (never through an existing file or link),
/// and only inside `root`.
pub fn create(root: &Path, rel: &str, text: &str) -> Result<Outcome> {
    let path = root.join(rel);
    if std::fs::symlink_metadata(&path).is_ok() {
        return Ok(Outcome::Kept(path));
    }
    let parent = path.parent().context("a file has a folder")?;
    std::fs::create_dir_all(parent)
        .map_err(|e| crate::errors::CliError::cannot_write(parent, &e))?;
    let real_root = std::fs::canonicalize(root)?;
    let real_parent = std::fs::canonicalize(parent)?;
    if !real_parent.starts_with(&real_root) {
        anyhow::bail!("refusing a path that leaves the project: {rel}");
    }
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| crate::errors::CliError::cannot_write(&path, &e))?;
    f.write_all(text.as_bytes())
        .map_err(|e| crate::errors::CliError::cannot_write(&path, &e))?;
    Ok(Outcome::Wrote(path))
}

/// Asks a yes/no question on the terminal; anything but yes means no.
fn ask(question: &str) -> Result<bool> {
    let mut err = anstream::stderr().lock();
    err.write_all(format!("  {question} [y/N] ").as_bytes())?;
    err.flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_lowercase().as_str(),
        "y" | "yes" | "s" | "sim"
    ))
}

/// The extras asked for on the command line.
pub struct Asked {
    pub workflow: bool,
    pub ignore: bool,
    pub hook: bool,
}

/// `lockpick init`. The language of the written files is `--lang`, or the
/// one detected from the environment.
pub fn run(root: &Path, asked: Asked, yes: bool, flag: Option<Lang>, lang: Lang) -> Result<()> {
    let Asked {
        workflow,
        ignore,
        hook,
    } = asked;
    use crate::render::{dim, green, paint, t};
    use std::fmt::Write as _;
    use std::io::IsTerminal;
    let lang = flag.unwrap_or(lang);
    let stack = detect(root);
    let interactive = !yes && std::io::stdin().is_terminal();
    let mut out = String::new();
    crate::render::brand_line(&mut out, lang, "init");
    let found = if stack.parts.is_empty() {
        t(lang, "nothing specific", "nada específico")
    } else {
        stack.parts.join(", ")
    };
    let _ = writeln!(
        out,
        "\n  {}{found}\n",
        paint(dim(), &format!("{:<10}", t(lang, "Detected", "Detectado")))
    );
    anstream::stdout().write_all(out.as_bytes())?;

    let mut files = vec![(crate::config::FILE_NAME, config_text(&stack, lang))];
    let ignore = ignore
        || (interactive
            && !root.join(".lockpickignore").exists()
            && ask(&t(
                lang,
                "Also write a .lockpickignore?",
                "Criar também um .lockpickignore?",
            ))?);
    if ignore {
        files.push((".lockpickignore", ignore_text(lang).to_string()));
    }
    let wf = ".github/workflows/lockpick.yml";
    let workflow = workflow
        || (interactive
            && !root.join(wf).exists()
            && ask(&t(
                lang,
                "Also write a GitHub workflow that runs lockpick ci on pull requests?",
                "Criar também um workflow do GitHub que roda lockpick ci nos pull requests?",
            ))?);
    if workflow {
        files.push((wf, workflow_text()));
    }
    let mut out = String::new();
    let kept = t(
        lang,
        "already there, left as it was",
        "já existe, ficou como estava",
    );
    for (rel, text) in files {
        let _ = match create(root, rel, &text)? {
            Outcome::Wrote(_) => writeln!(out, "  {} {rel}", paint(green(), "✓")),
            Outcome::Kept(_) => {
                writeln!(out, "  {} {rel} {}", paint(dim(), "·"), paint(dim(), &kept))
            }
        };
    }
    // The hook goes in last: it is the only step that touches git's files,
    // and only in a git repository.
    let in_git =
        std::fs::canonicalize(root).is_ok_and(|r| r.ancestors().any(|a| a.join(".git").exists()));
    let hook = hook
        || (interactive
            && in_git
            && ask(&t(
                lang,
                "Also install the pre-commit hook (blocks a commit that adds a critical or high finding)?",
                "Instalar também o hook de pre-commit (bloqueia o commit que adiciona achado crítico ou alto)?",
            ))?);
    if hook {
        out.push_str(&crate::render::hook_installed(
            &lockpick_mcp::hook::install(root)?,
            lang,
        ));
    }
    out.push('\n');
    crate::render::next(&mut out, lang, "lockpick scan");
    out.push('\n');
    let mut stdout = anstream::stdout().lock();
    stdout.write_all(out.as_bytes())?;
    stdout.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        for (rel, text) in files {
            let p = tmp.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        tmp
    }

    #[test]
    fn detects_four_kinds_of_project() {
        let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let next = detect(&examples.join("next-supabase-vulnerable"));
        assert!(next.parts.starts_with(&["Next.js"]), "{next:?}");
        assert!(
            next.parts.contains(&"Supabase") && next.parts.contains(&"Stripe"),
            "{next:?}"
        );
        let vite = detect(&examples.join("vite-firebase-vulnerable"));
        assert!(
            vite.parts.contains(&"Vite") && vite.parts.contains(&"Firebase"),
            "{vite:?}"
        );
        assert!(!vite.parts.contains(&"Next.js"));

        let expo = project(&[(
            "package.json",
            r#"{"dependencies":{"expo":"51","@supabase/supabase-js":"2","openai":"4"}}"#,
        )]);
        assert_eq!(detect(expo.path()).parts, ["Expo", "Supabase", "OpenAI"]);
        let python = project(&[("requirements.txt", "flask\n"), ("wrangler.toml", "")]);
        assert_eq!(detect(python.path()).parts, ["Cloudflare"]);
    }

    #[test]
    fn written_config_is_valid_and_says_what_was_found() {
        let stack = Stack {
            parts: vec!["Next.js", "Supabase"],
        };
        for lang in [Lang::En, Lang::Pt] {
            let text = config_text(&stack, lang);
            assert!(text.contains("Next.js, Supabase"));
            let loaded = crate::config::parse(
                Path::new("lockpick.toml"),
                &text,
                lockpick_engine::builtin_rules(),
            )
            .unwrap();
            assert_eq!(loaded.lang(), Some(lang));
        }
    }

    #[test]
    fn the_workflow_is_pinned_and_read_only() {
        let w = workflow_text();
        assert!(w.contains("permissions:\n  contents: read"));
        assert!(w.contains("persist-credentials: false"));
        for line in w.lines().filter(|l| l.contains("uses:")) {
            let pin = line.split('@').nth(1).unwrap();
            assert_eq!(pin.split(' ').next().unwrap().len(), 40, "{line}");
        }
        assert!(w.contains("origin/${{ github.base_ref || 'main' }}"), "{w}");
    }

    /// npm stopped at 0.1.2 while the releases went on: a workflow that runs
    /// `npx @lockpickhq/cli@<this version>` asks for a package that is not
    /// there. It downloads this exact version from the releases through the
    /// official action instead.
    #[test]
    fn the_workflow_runs_this_version_from_the_releases() {
        let w = workflow_text();
        assert!(!w.contains("npx") && !w.contains("@lockpickhq/cli"), "{w}");
        let uses: Vec<&str> = w
            .lines()
            .filter_map(|l| l.trim().trim_start_matches("- ").strip_prefix("uses: "))
            .collect();
        assert_eq!(uses.len(), 2, "{w}");
        assert_eq!(uses[1], ACTION);
        assert!(ACTION.starts_with("lockpickhq/lockpick-action@"));
        let version = format!("version: \"{}\"\n", lockpick_engine::VERSION);
        assert!(w.contains(&version), "{w}");
        // SARIF upload and the comment need write permissions; the job has none.
        assert!(w.contains("sarif: \"false\"") && w.contains("comment: \"false\""));
        // The action runs `lockpick ci`, which came in 0.2.0.
        let v: Vec<u32> = lockpick_engine::VERSION
            .split(['.', '-'])
            .take(2)
            .map(|p| p.parse().unwrap())
            .collect();
        assert!(v >= vec![0, 2], "{}", lockpick_engine::VERSION);
    }

    /// Offline: the version the workflow asks for has its CHANGELOG.md
    /// section, the release workflow's own check. That workflow refuses a tag
    /// that does not match Cargo.toml and publishes the binaries of every tag.
    #[test]
    fn the_workflow_version_is_released() {
        let changelog = include_str!("../../../CHANGELOG.md");
        let heading = format!("\n## [{}]", lockpick_engine::VERSION);
        assert!(
            changelog.contains(&heading),
            "no {heading:?} in CHANGELOG.md"
        );
    }

    /// Online, run by hand: the release the workflow downloads is published.
    /// `cargo test -p lockpick-cli -- --ignored the_workflow_version_is_published`
    #[test]
    #[ignore]
    fn the_workflow_version_is_published() {
        let tmp = tempfile::tempdir().unwrap();
        let sums = tmp.path().join("SHA256SUMS");
        let url = format!(
            "https://github.com/lockpickhq/lockpick-releases/releases/download/v{}/SHA256SUMS",
            lockpick_engine::VERSION
        );
        crate::update::download(&url, &sums, 1 << 20).unwrap();
        let sums = std::fs::read_to_string(sums).unwrap();
        assert!(
            sums.contains("lockpick-x86_64-unknown-linux-musl.tar.gz"),
            "{sums}"
        );
    }

    #[test]
    fn never_overwrites() {
        let tmp = project(&[("lockpick.toml", "mine\n")]);
        let out = create(tmp.path(), "lockpick.toml", "theirs\n").unwrap();
        assert!(matches!(out, Outcome::Kept(_)));
        assert_eq!(
            std::fs::read_to_string(tmp.path().join("lockpick.toml")).unwrap(),
            "mine\n"
        );
        let out = create(tmp.path(), ".github/workflows/lockpick.yml", "x").unwrap();
        assert!(matches!(out, Outcome::Wrote(_)));
    }
}
