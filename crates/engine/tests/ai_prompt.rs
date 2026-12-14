// SPDX-License-Identifier: AGPL-3.0-only
//! "Ask your AI to fix it" (N1) on the vulnerable example: every problem
//! with no automatic fix gets a text with what is wrong, the file, what must
//! not change and how to check; doing by hand what the text asks makes the
//! problem go away, and the re-check tells a fix from a hidden problem.

use lockpick_engine::fix::prompt::{ai_prompt, retest, Outcome};
use lockpick_engine::{builtin_rules, scan, Finding, Hidden, HiddenKind, Report, ScanOptions};
use std::path::{Path, PathBuf};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn copy_example(name: &str) -> tempfile::TempDir {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let target = to.join(e.file_name());
            if e.file_type().unwrap().is_dir() {
                copy(&e.path(), &target);
            } else {
                std::fs::copy(e.path(), target).unwrap();
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    copy(&example(name), dir.path());
    dir
}

fn find<'a>(r: &'a Report, rule: &str, file: &str) -> &'a Finding {
    r.findings
        .iter()
        .find(|f| f.rule_id == rule && f.file == file)
        .unwrap_or_else(|| panic!("{rule} in {file}"))
}

fn prompt_of(f: &Finding) -> lockpick_engine::L {
    ai_prompt(f, builtin_rules().get(&f.rule_id).map(|r| &r.rule))
}

#[test]
fn every_manual_problem_gets_a_text_with_the_four_parts() {
    let r = scan(
        &example("next-supabase-vulnerable"),
        &ScanOptions::default(),
    )
    .unwrap();
    let manual: Vec<&Finding> = r
        .findings
        .iter()
        .filter(|f| {
            builtin_rules()
                .get(&f.rule_id)
                .is_some_and(|c| c.rule.autofix.is_none())
        })
        .collect();
    assert!(manual.len() >= 5, "{}", manual.len());
    for f in manual {
        let p = prompt_of(f);
        for (text, parts) in [
            (
                &p.en,
                [
                    "Problem:",
                    "File:",
                    "How to fix:",
                    "What must not change:",
                    "How to check:",
                ],
            ),
            (
                &p.pt,
                [
                    "Problema:",
                    "Arquivo:",
                    "Como corrigir:",
                    "O que não pode mudar:",
                    "Como conferir:",
                ],
            ),
        ] {
            for part in parts {
                assert!(text.contains(part), "{} lacks {part:?}:\n{text}", f.rule_id);
            }
            assert!(text.contains(&f.rule_id), "{text}");
            assert!(text.contains(&format!("{}", f.file)), "{text}");
            assert!(text.contains(&f.line.to_string()), "{text}");
            // `lockpick-ignore` only shows up where the text forbids it.
            assert_eq!(text.matches("lockpick-ignore").count(), 1, "{text}");
            // The code is shown masked, as in the report.
            assert!(!text.contains("my-super-secret-jwt-key-2024"), "{text}");
            assert!(!text.contains("{{"), "{text}");
        }
    }
}

#[test]
fn the_text_applied_by_hand_makes_the_problem_go_away() {
    let dir = copy_example("next-supabase-vulnerable");
    let root = dir.path();
    let before = scan(root, &ScanOptions::default()).unwrap();

    // LP-API-001: the text asks for the current user and a 401 when there is
    // none, then a check that this user may see the data (an admin route).
    let route = "app/api/admin/users/route.ts";
    let api = find(&before, "LP-API-001", route).clone();
    let p = prompt_of(&api);
    assert!(p.en.contains("getUser()"), "{}", p.en);
    assert!(p.en.contains("401"), "{}", p.en);
    std::fs::write(
        root.join(route),
        r#"import { NextResponse } from "next/server";
import { createClient } from "@supabase/supabase-js";
import { createServerClient } from "@supabase/ssr";
import { cookies } from "next/headers";

const admin = createClient(
  process.env.NEXT_PUBLIC_SUPABASE_URL!,
  process.env.SUPABASE_SERVICE_ROLE_KEY!,
);

export async function GET() {
  const cookieStore = await cookies();
  const supabase = createServerClient(
    process.env.NEXT_PUBLIC_SUPABASE_URL!,
    process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY!,
    { cookies: { getAll: () => cookieStore.getAll(), setAll: () => {} } },
  );
  const { data: { user } } = await supabase.auth.getUser();
  if (!user) return new Response("Unauthorized", { status: 401 });
  if (user.app_metadata?.role !== "admin") return new Response("Forbidden", { status: 403 });

  const { data } = await admin.from("profiles").select("*, orders(*)");
  return NextResponse.json(data);
}
"#,
    )
    .unwrap();

    // LP-SEC-008: the text asks to read the secret from the environment.
    let auth = "lib/auth.ts";
    let jwt = find(&before, "LP-SEC-008", auth).clone();
    assert!(prompt_of(&jwt).en.contains("environment"));
    let text = std::fs::read_to_string(root.join(auth)).unwrap();
    std::fs::write(
        root.join(auth),
        text.replace(
            "\"my-super-secret-jwt-key-2024\"",
            "process.env.JWT_SECRET!",
        ),
    )
    .unwrap();

    let after = scan(root, &ScanOptions::default()).unwrap();
    let checks = retest(root, &before, &after);
    for f in [&api, &jwt] {
        let c = checks
            .iter()
            .find(|c| c.fingerprint == f.fingerprint)
            .unwrap_or_else(|| panic!("{} was not re-checked", f.rule_id));
        assert_eq!(c.outcome, Outcome::Fixed, "{c:?}");
    }
    // And the change did not bring a new problem into those files.
    let new: Vec<String> = after
        .findings
        .iter()
        .filter(|f| f.file == route || f.file == auth)
        .filter(|f| {
            !before
                .findings
                .iter()
                .any(|b| b.fingerprint == f.fingerprint)
        })
        .map(|f| format!("{} {}:{}", f.rule_id, f.file, f.line))
        .collect();
    assert!(new.is_empty(), "{new:?}");
    // What nobody touched is not in the re-check: it is still there.
    let actions = find(&before, "LP-API-002", "app/actions.ts");
    assert!(after
        .findings
        .iter()
        .any(|f| f.fingerprint == actions.fingerprint));
    assert!(checks.iter().all(|c| c.fingerprint != actions.fingerprint));
}

#[test]
fn a_hidden_problem_is_not_a_fix() {
    let dir = copy_example("next-supabase-vulnerable");
    let root = dir.path();
    let before = scan(root, &ScanOptions::default()).unwrap();
    let route = "app/api/admin/users/route.ts";
    let api = find(&before, "LP-API-001", route).clone();

    // The "fix" an AI must not make: silencing the rule.
    let text = std::fs::read_to_string(root.join(route)).unwrap();
    std::fs::write(
        root.join(route),
        text.replace(
            "export async function GET()",
            "// lockpick-ignore LP-API-001\nexport async function GET()",
        ),
    )
    .unwrap();
    let after = scan(root, &ScanOptions::default()).unwrap();
    assert!(!after
        .findings
        .iter()
        .any(|f| f.fingerprint == api.fingerprint));
    let c = retest(root, &before, &after)
        .into_iter()
        .find(|c| c.fingerprint == api.fingerprint)
        .unwrap();
    assert_eq!(c.outcome, Outcome::Hidden);

    // Same with an exception in lockpick.toml (the CLI and the app apply
    // the settings; here, the report they make).
    let jwt = find(&before, "LP-SEC-008", "lib/auth.ts").clone();
    let mut after = before.clone();
    after.findings.retain(|f| f.fingerprint != jwt.fingerprint);
    after.hidden.push(Hidden {
        kind: HiddenKind::Exception,
        rule_id: Some("LP-SEC-008".into()),
        path: Some("lib/auth.ts".into()),
        fingerprint: None,
        reason: Some("later".into()),
        expires: None,
        count: 1,
        worst: Some(jwt.severity),
        critical: 0,
    });
    let c = retest(root, &before, &after);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].outcome, Outcome::Hidden);
    // An ignored path hides every rule of the files it covers.
    after.hidden[0].kind = HiddenKind::Ignore;
    after.hidden[0].rule_id = None;
    assert_eq!(retest(root, &before, &after)[0].outcome, Outcome::Hidden);
}

#[test]
fn a_problem_that_moved_is_still_open() {
    let r = scan(
        &example("next-supabase-vulnerable"),
        &ScanOptions::default(),
    )
    .unwrap();
    let f = find(&r, "LP-API-001", "app/api/admin/users/route.ts").clone();
    // The AI rewrote the lines around it: same rule, same file, new fingerprint.
    let mut after = r.clone();
    for g in after.findings.iter_mut() {
        if g.fingerprint == f.fingerprint {
            g.fingerprint = "moved".into();
        }
    }
    let c = retest(Path::new("."), &r, &after);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].outcome, Outcome::Open);
    assert_eq!(c[0].now.as_deref(), Some("moved"));
}
