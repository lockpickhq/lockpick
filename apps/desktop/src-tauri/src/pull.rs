// SPDX-License-Identifier: AGPL-3.0-only
//! Opening the reviewed "Fix all" as a pull request (DK6).
//!
//! The commit holds exactly the patches the user saw: before anything is
//! written, every file's blob at the downloaded commit is read back from
//! GitHub and must be byte for byte the `before` the plan was made from (a
//! file GitHub's tarball rewrote, or one that is a link or a submodule
//! there, stops it). The branch `lockpick/fix-<rule>` (or `lockpick/fix-all`)
//! starts at that commit, so the pull request's diff is the preview's diff.
//! Everything goes through the Git data API with the user's own token: no
//! git, no push, nothing through a Lockpick server.

use crate::error::{localized, Code};
use crate::github::{self, Github};
use crate::net::Net;
use crate::remote::RemoteInfo;
use anyhow::{anyhow, bail, Result};
use base64::Engine as _;
use lockpick_engine::fix::FixAll;
use lockpick_engine::model::Scorecard;
use lockpick_engine::{builtin_rules, Lang};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Serialize)]
pub struct PullResult {
    pub url: String,
    pub number: u64,
    pub branch: String,
}

/// `lockpick/fix-lp-sec-001` for one rule, `lockpick/fix-all` for more.
pub fn branch_name(rules: &BTreeSet<String>) -> String {
    match rules.iter().next() {
        Some(r) if rules.len() == 1 => format!("lockpick/fix-{}", r.to_ascii_lowercase()),
        _ => "lockpick/fix-all".to_string(),
    }
}

fn rules_of(all: &FixAll) -> BTreeSet<String> {
    all.plan
        .patches
        .iter()
        .flat_map(|p| p.rules.iter().cloned())
        .collect()
}

fn title_of(id: &str, lang: Lang) -> String {
    builtin_rules()
        .get(id)
        .map(|r| r.rule.title.get(lang).to_string())
        .unwrap_or_else(|| id.to_string())
}

/// Text from the repository (file names) inside Markdown: in a code span,
/// with nothing that can close it or start a line of its own.
fn code(s: &str) -> String {
    let clean: String = s.chars().filter(|c| !c.is_control() && *c != '`').collect();
    format!("`{clean}`")
}

fn grade(s: &Scorecard) -> String {
    match (s.grade, s.overall) {
        (Some(g), Some(n)) => format!("{g} ({n})"),
        _ => "—".to_string(),
    }
}

/// The pull request's title and description: what changes, the grade
/// before and after (the re-scan with the plan written, not an estimate),
/// and what only a person can do.
pub fn describe(info: &RemoteInfo, all: &FixAll, lang: Lang) -> (String, String) {
    let pt = lang == Lang::Pt;
    let rules = rules_of(all);
    let title = if rules.len() == 1 {
        let r = rules.iter().next().expect("one");
        format!("Lockpick: {} ({r})", title_of(r, lang))
    } else if pt {
        format!("Lockpick: {} correções de segurança", rules.len())
    } else {
        format!("Lockpick: {} security fixes", rules.len())
    };
    let mut b = String::new();
    let (h_grade, h_rules, h_files, h_yours, foot) = if pt {
        (
            "Nota",
            "Correções",
            "Arquivos",
            "O que só você pode fazer",
            "Aberto pelo Lockpick desktop, depois de revisado arquivo por arquivo no app. O laudo e o código não saíram do computador de quem abriu; este pull request foi feito com o token da própria pessoa.",
        )
    } else {
        (
            "Grade",
            "Fixes",
            "Files",
            "What only you can do",
            "Opened by Lockpick desktop, after a file-by-file review in the app. The report and the code never left the computer of whoever opened it; this pull request was made with their own token.",
        )
    };
    b.push_str(&format!(
        "**{h_grade}:** {} → {}\n\n",
        grade(&all.before),
        grade(&all.predicted)
    ));
    b.push_str(&format!("### {h_rules}\n\n"));
    for r in &rules {
        b.push_str(&format!("- `{r}` {}\n", title_of(r, lang)));
    }
    b.push_str(&format!("\n### {h_files}\n\n"));
    for p in &all.plan.patches {
        let diff = p.diff();
        let count = |c: char| {
            diff.lines()
                .filter(|l| l.starts_with(c) && !l.starts_with(&format!("{c}{c}{c}")))
                .count()
        };
        b.push_str(&format!(
            "- {} +{} −{}\n",
            code(&p.file),
            count('+'),
            count('-')
        ));
    }
    if !all.plan.notes.is_empty() {
        b.push_str(&format!("\n### {h_yours}\n\n"));
        for n in &all.plan.notes {
            b.push_str(&format!("- `{}` {}\n", n.rule_id, n.text.get(lang)));
        }
    }
    b.push_str(&format!(
        "\n<sub>{foot} `{}` @ `{}`</sub>\n",
        info.full_name,
        &info.sha[..12.min(info.sha.len())]
    ));
    (title, b)
}

fn refused(detail: impl std::fmt::Display) -> anyhow::Error {
    localized(
        Code::Other,
        format!(
            "The pull request was not opened: {detail}. Nothing was written to the repository."
        ),
        format!("O pull request não foi aberto: {detail}. Nada foi escrito no repositório."),
    )
}

fn no_write() -> anyhow::Error {
    localized(
        Code::GithubAuth,
        "GitHub refused to write to this repository: the Lockpick App needs access to it with permission to change code and open pull requests. Choose the repository again on GitHub.",
        "O GitHub recusou escrever neste repositório: o App do Lockpick precisa de acesso a ele com permissão para mudar código e abrir pull requests. Escolha o repositório de novo no GitHub.",
    )
}

/// A tree entry of `path` at `root_tree`: `(mode, blob sha)`, or `None` if
/// nothing is there.
async fn entry_at(
    gh: &Github,
    net: &Net,
    repo: &str,
    root_tree: &str,
    path: &str,
    trees: &mut HashMap<String, Value>,
) -> Result<Option<(String, String)>> {
    let parts: Vec<&str> = path.split('/').collect();
    let mut tree = root_tree.to_string();
    for (i, part) in parts.iter().enumerate() {
        if !trees.contains_key(&tree) {
            let v = gh
                .get(
                    net,
                    &format!("{}/repos/{repo}/git/trees/{tree}", github::API),
                )
                .await?;
            if v.get("truncated").and_then(Value::as_bool) == Some(true) {
                return Err(refused(format!(
                    "the folder of {} is too large to read",
                    code(path)
                )));
            }
            trees.insert(tree.clone(), v);
        }
        let found = trees[&tree]
            .get("tree")
            .and_then(Value::as_array)
            .and_then(|l| {
                l.iter()
                    .find(|e| e.get("path").and_then(Value::as_str) == Some(part))
            })
            .map(|e| {
                let s = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                (s("type"), s("mode"), s("sha"))
            });
        let Some((kind, mode, sha)) = found else {
            return Ok(None);
        };
        if !valid_sha(&sha) {
            bail!("GitHub answered with an odd object id");
        }
        if i + 1 == parts.len() {
            if kind != "blob" || !matches!(mode.as_str(), "100644" | "100755") {
                return Err(refused(format!(
                    "{} is a link or a submodule on GitHub",
                    code(path)
                )));
            }
            return Ok(Some((mode, sha)));
        }
        if kind != "tree" {
            return Err(refused(format!("{} is not a folder on GitHub", code(part))));
        }
        tree = sha;
    }
    Ok(None)
}

fn valid_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|c| c.is_ascii_hexdigit())
}

/// Opens the pull request for the plan the user reviewed.
pub async fn open(
    gh: &Github,
    net: &Net,
    info: &RemoteInfo,
    all: &FixAll,
    lang: Lang,
) -> Result<PullResult> {
    let repo = &info.full_name;
    if !github::valid_full_name(repo) || !valid_sha(&info.sha) || info.branch.is_empty() {
        bail!("this folder is not a downloaded repository");
    }
    if all.plan.patches.is_empty() {
        return Err(refused("there is nothing to change"));
    }
    let commit = gh
        .get(
            net,
            &format!("{}/repos/{repo}/git/commits/{}", github::API, info.sha),
        )
        .await?;
    let root_tree = commit
        .get("tree")
        .and_then(|t| t.get("sha"))
        .and_then(Value::as_str)
        .filter(|s| valid_sha(s))
        .ok_or_else(|| anyhow!("the commit has no tree"))?
        .to_string();

    // Every file as GitHub has it at that commit must be what the plan was
    // made from.
    let mut trees = HashMap::new();
    let mut entries = Vec::new();
    for p in &all.plan.patches {
        let at = entry_at(gh, net, repo, &root_tree, &p.file, &mut trees).await?;
        let mode = match (&p.before, at) {
            (None, None) => "100644".to_string(),
            (None, Some(_)) => {
                return Err(refused(format!(
                    "{} already exists on GitHub",
                    code(&p.file)
                )))
            }
            (Some(_), None) => return Err(refused(format!("{} is not on GitHub", code(&p.file)))),
            (Some(before), Some((mode, sha))) => {
                let blob = gh
                    .get(
                        net,
                        &format!("{}/repos/{repo}/git/blobs/{sha}", github::API),
                    )
                    .await?;
                let b64: String = blob
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(b64)
                    .map_err(|_| anyhow!("GitHub answered with an odd file"))?;
                if bytes != before.as_bytes() {
                    return Err(refused(format!(
                        "{} on GitHub is not the file that was scanned (it changed, or GitHub's download rewrote it)",
                        code(&p.file)
                    )));
                }
                mode
            }
        };
        entries.push(json!({ "path": p.file, "mode": mode, "type": "blob", "content": p.after }));
    }

    let (title, body) = describe(info, all, lang);
    let send = |method, url: String, payload: Value| async move {
        let (status, v) = gh.send(net, method, &url, &payload).await?;
        Ok::<_, anyhow::Error>((status, v))
    };
    let created = |(status, v): (u16, Value), what: &str| -> Result<Value> {
        match status {
            200 | 201 => Ok(v),
            403 | 404 => Err(no_write()),
            _ => Err(refused(format!(
                "GitHub refused the {what} (HTTP {status})"
            ))),
        }
    };

    let tree = created(
        send(
            reqwest::Method::POST,
            format!("{}/repos/{repo}/git/trees", github::API),
            json!({ "base_tree": root_tree, "tree": entries }),
        )
        .await?,
        "files",
    )?;
    let tree_sha = tree
        .get("sha")
        .and_then(Value::as_str)
        .filter(|s| valid_sha(s))
        .ok_or_else(|| anyhow!("no tree"))?;
    let message = format!(
        "{title}\n\n{}",
        rules_of(all)
            .iter()
            .map(|r| format!("- {r}: {}", title_of(r, Lang::En)))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let new_commit = created(
        send(
            reqwest::Method::POST,
            format!("{}/repos/{repo}/git/commits", github::API),
            json!({ "message": message, "tree": tree_sha, "parents": [info.sha] }),
        )
        .await?,
        "commit",
    )?;
    let commit_sha = new_commit
        .get("sha")
        .and_then(Value::as_str)
        .filter(|s| valid_sha(s))
        .ok_or_else(|| anyhow!("no commit"))?
        .to_string();

    // A branch of the same name already there (an earlier pull request):
    // the next free one, never over it.
    let base = branch_name(&rules_of(all));
    let mut branch = None;
    for n in 1..=20 {
        let name = if n == 1 {
            base.clone()
        } else {
            format!("{base}-{n}")
        };
        let r = send(
            reqwest::Method::POST,
            format!("{}/repos/{repo}/git/refs", github::API),
            json!({ "ref": format!("refs/heads/{name}"), "sha": commit_sha }),
        )
        .await?;
        if r.0 == 422 {
            continue;
        }
        created(r, "branch")?;
        branch = Some(name);
        break;
    }
    let branch = branch.ok_or_else(|| refused("every lockpick/fix branch name is taken"))?;

    let pr = created(
        send(
            reqwest::Method::POST,
            format!("{}/repos/{repo}/pulls", github::API),
            json!({ "title": title, "head": branch, "base": info.branch, "body": body, "maintainer_can_modify": true }),
        )
        .await?,
        "pull request",
    )?;
    let number = pr
        .get("number")
        .and_then(Value::as_u64)
        .ok_or_else(|| anyhow!("no pull request number"))?;
    Ok(PullResult {
        url: github::pull_page(repo, number)?,
        number,
        branch,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_names() {
        let one: BTreeSet<String> = ["LP-SEC-001".to_string()].into();
        assert_eq!(branch_name(&one), "lockpick/fix-lp-sec-001");
        let two: BTreeSet<String> = ["LP-SEC-001".to_string(), "LP-SUPA-002".to_string()].into();
        assert_eq!(branch_name(&two), "lockpick/fix-all");
    }

    #[test]
    fn file_names_cannot_break_the_description() {
        assert_eq!(code("a`b\n## x"), "`ab## x`");
        assert_eq!(code("src/app.ts"), "`src/app.ts`");
    }
}
