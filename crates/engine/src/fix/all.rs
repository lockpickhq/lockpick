// SPDX-License-Identifier: AGPL-3.0-only
//! "Fix everything" (MT7): one call that plans every automatic fix, finds
//! the conflicts and predicts the score the project gets once it is written.
//! The desktop (review per file, one button) and `lockpick fix --all` are
//! built on it.
//!
//! The prediction is not an estimate: it is the score of a re-scan with the
//! plan as an overlay ([`verify`]), the same scan that runs after writing.
//! Leaving findings out (the user rejects a block) is a new [`Selection`] and
//! a new call: patches can depend on each other, so a subset is planned and
//! verified on its own, never cut out of a bigger plan.

use super::{plan_selection, verify, FixPlan, Selection};
use crate::model::{Report, Scorecard};
use crate::scan::ScanOptions;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What fixing everything (or a [`Selection`]) does to a project.
#[derive(Debug)]
pub struct FixAll {
    /// The patches, one per file; write it with [`FixPlan::apply_tx`] and
    /// the [`FixPlan::token`] the user approved.
    pub plan: FixPlan,
    /// The score now.
    pub before: Scorecard,
    /// The score once the plan is written.
    pub predicted: Scorecard,
    /// The project as it will scan once the plan is written.
    pub after: Report,
    /// Fingerprints of the findings that are gone once the plan is written
    /// (the targeted ones, and any other a patch closes on the way).
    pub closed: Vec<String>,
    /// Findings the plan meant to close that the re-scan still shows: the
    /// plan is not applied while this is not empty.
    pub still_open: Vec<String>,
    /// Findings that stay because nothing targeted them (no automatic fix,
    /// or left out of the selection): the user handles them by hand.
    pub manual: Vec<String>,
    /// Findings the re-scan shows that were not there before. A fix must
    /// never add one; the plan is not applied while this is not empty.
    pub introduced: Vec<String>,
}

impl FixAll {
    /// True when the plan can be offered with one button: something to
    /// write, no conflict, and the re-scan proves every targeted finding
    /// closes with nothing new opened.
    pub fn ready(&self) -> bool {
        !self.plan.is_empty()
            && self.plan.conflicts.is_empty()
            && self.still_open.is_empty()
            && self.introduced.is_empty()
    }
}

/// Plans every automatic fix for `report`, scanned from `root` with `opts`
/// and then passed through `refine`: whatever the caller does to a fresh
/// scan before showing it (`lockpick.toml` ignores, ...), `&|_| {}` for
/// nothing. The re-scan goes through it too, so the prediction counts what
/// the user will see.
pub fn plan_all(
    root: &Path,
    report: &Report,
    opts: &ScanOptions,
    refine: &dyn Fn(&mut Report),
) -> Result<FixAll> {
    plan_all_selection(root, report, &Selection::default(), opts, refine)
}

/// [`plan_all`] for part of the findings: what is left after the user
/// rejected some (by fingerprint) or kept only some rules.
pub fn plan_all_selection(
    root: &Path,
    report: &Report,
    sel: &Selection,
    opts: &ScanOptions,
    refine: &dyn Fn(&mut Report),
) -> Result<FixAll> {
    let plan = plan_selection(root, report, sel)?;
    let after = if plan.is_empty() {
        report.clone()
    } else {
        let mut after = verify(root, report, &plan, opts)?.after;
        refine(&mut after);
        after
    };
    let (stays, introduced) = pair(report, &after);
    let targeted: BTreeSet<&str> = plan.targeted.iter().map(String::as_str).collect();
    let fps = |pick: &dyn Fn(&str) -> bool| -> Vec<String> {
        report
            .findings
            .iter()
            .map(|f| f.fingerprint.as_str())
            .filter(|fp| pick(fp))
            .map(str::to_string)
            .collect()
    };
    let closed = fps(&|fp| !stays.contains(fp));
    let still_open = fps(&|fp| stays.contains(fp) && targeted.contains(fp));
    let manual = fps(&|fp| stays.contains(fp) && !targeted.contains(fp));
    Ok(FixAll {
        before: report.scorecard(),
        predicted: after.scorecard(),
        plan,
        after,
        closed,
        still_open,
        manual,
        introduced,
    })
}

/// Which findings of `before` are still in `after`, and which findings of
/// `after` are new. The same finding keeps its fingerprint unless a patch
/// rewrote the very line it flags (renaming the variable on it): those are
/// paired by rule and file, in report order, before anything counts as new.
fn pair<'a>(before: &'a Report, after: &'a Report) -> (BTreeSet<&'a str>, Vec<String>) {
    let was: BTreeSet<&str> = before
        .findings
        .iter()
        .map(|f| f.fingerprint.as_str())
        .collect();
    let now: BTreeSet<&str> = after
        .findings
        .iter()
        .map(|f| f.fingerprint.as_str())
        .collect();
    let mut stays: BTreeSet<&str> = was.intersection(&now).copied().collect();
    let mut gone: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
    for f in before
        .findings
        .iter()
        .filter(|f| !now.contains(f.fingerprint.as_str()))
    {
        gone.entry((f.rule_id.as_str(), f.file.as_str()))
            .or_default()
            .push(f.fingerprint.as_str());
    }
    let mut introduced = Vec::new();
    for f in after
        .findings
        .iter()
        .filter(|f| !was.contains(f.fingerprint.as_str()))
    {
        let same = gone
            .get_mut(&(f.rule_id.as_str(), f.file.as_str()))
            .filter(|v| !v.is_empty())
            .map(|v| v.remove(0));
        match same {
            Some(fp) => {
                stays.insert(fp);
            }
            None => introduced.push(f.fingerprint.clone()),
        }
    }
    (stays, introduced)
}
