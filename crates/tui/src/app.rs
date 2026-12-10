// SPDX-License-Identifier: AGPL-3.0-only
//! The state of the UI and what each key does. Drawing is in `view`.

use crate::{t, Options, Outcome, Rescan};
use lockpick_engine::fix::{self, FixPlan, Selection};
use lockpick_engine::model::Category;
use lockpick_engine::{Finding, Lang, Report, ScanOptions};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::PathBuf;

/// The three panels, in Tab order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    List,
    Detail,
    Diff,
}

impl Pane {
    const ALL: [Pane; 3] = [Pane::List, Pane::Detail, Pane::Diff];

    fn step(self, by: isize) -> Pane {
        let i = Pane::ALL.iter().position(|p| *p == self).unwrap_or(0) as isize;
        Pane::ALL[(i + by).rem_euclid(Pane::ALL.len() as isize) as usize]
    }
}

/// Slow work a key asks for. The loop announces it, redraws, then runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// Plan the fix of the selected finding and prove it with a re-scan.
    Preview,
    /// Write the previewed fix (with a backup), then scan again.
    Apply,
    /// Plan every automatic fix at once (`fix::plan_all`) and prove it.
    PreviewAll,
    /// Put back the files of the last fix, then scan again.
    Undo,
    Rescan,
}

/// A fix shown in the diff panel, waiting for `y`.
pub(crate) struct Preview {
    pub plan: FixPlan,
    /// The finding it was planned for.
    pub fingerprint: String,
    /// Findings the plan targets, and how many the re-scan no longer sees.
    pub targeted: usize,
    pub closed: usize,
    /// Findings the patched project would have that it does not have now.
    pub new: usize,
    /// For "fix everything": the grade now and the grade once written.
    pub grades: Option<(String, String)>,
}

/// A row of the category sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoryRow {
    pub category: Category,
    pub score: u32,
    pub findings: usize,
}

pub struct App<'a> {
    pub(crate) root: PathBuf,
    pub(crate) lang: Lang,
    pub(crate) color: bool,
    pub(crate) palette: crate::theme::Palette,
    /// 24-bit color (tokens v3), see [`crate::theme::truecolor`].
    pub(crate) truecolor: bool,
    pub(crate) report: Report,
    rescan: Rescan<'a>,
    /// Index into [`App::findings`] (the findings the filter lets through).
    pub(crate) selected: usize,
    /// Only the findings of this category (`c` / `C`).
    pub(crate) filter: Option<Category>,
    pub(crate) focus: Pane,
    pub(crate) detail_scroll: u16,
    pub(crate) diff_scroll: u16,
    pub(crate) preview: Option<Preview>,
    pub(crate) help: bool,
    /// The one line that says what just happened (read by screen readers).
    pub(crate) status: String,
    /// The status is an error or a warning.
    pub(crate) alert: bool,
    fixes: usize,
    quit: bool,
}

const PAGE: usize = 10;

impl<'a> App<'a> {
    pub fn new(opts: Options<'a>) -> App<'a> {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let mut app = App {
            root: opts.root,
            lang: opts.lang,
            color: opts.color,
            palette: crate::theme::Palette::detect(&env),
            truecolor: crate::theme::truecolor(crate::theme::Palette::detect(&env), &env),
            report: opts.report,
            rescan: opts.rescan,
            selected: 0,
            filter: None,
            focus: Pane::List,
            detail_scroll: 0,
            diff_scroll: 0,
            preview: None,
            help: false,
            status: String::new(),
            alert: false,
            fixes: 0,
            quit: false,
        };
        sort(&mut app.report);
        app.status = app.position();
        app
    }

    pub fn done(&self) -> bool {
        self.quit
    }

    pub fn outcome(self) -> Outcome {
        Outcome {
            report: self.report,
            fixes: self.fixes,
        }
    }

    /// The findings shown: all of them, or the filtered category's.
    pub fn findings(&self) -> Vec<&Finding> {
        self.report
            .findings
            .iter()
            .filter(|f| {
                self.filter
                    .is_none_or(|c| self.report.category_of(&f.rule_id) == c)
            })
            .collect()
    }

    pub fn selected(&self) -> Option<&Finding> {
        self.findings().get(self.selected).copied()
    }

    /// The category the list is narrowed to, if any.
    pub fn filter(&self) -> Option<Category> {
        self.filter
    }

    /// The sidebar: every scored category, worst first.
    pub fn categories(&self) -> Vec<CategoryRow> {
        let mut rows: Vec<CategoryRow> = self
            .report
            .scorecard()
            .categories
            .iter()
            .map(|c| CategoryRow {
                category: c.category,
                score: c.score,
                findings: c.findings,
            })
            .collect();
        rows.sort_by_key(|r| r.score);
        rows
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn focus(&self) -> Pane {
        self.focus
    }

    pub fn previewing(&self) -> bool {
        self.preview.is_some()
    }

    fn say(&mut self, text: String) {
        self.status = text;
        self.alert = false;
    }

    fn warn(&mut self, text: String) {
        self.status = text;
        self.alert = true;
    }

    /// "3 of 12: HIGH LP-SUPA-001 supabase/migrations/1.sql:4".
    fn position(&self) -> String {
        let lang = self.lang;
        let Some(f) = self.selected() else {
            return t(
                lang,
                "No problems found. q quits, r scans again.",
                "Nenhum problema encontrado. q sai, r varre de novo.",
            );
        };
        format!(
            "{} {} {}: {} {} {}:{}",
            self.selected + 1,
            t(lang, "of", "de"),
            self.findings().len(),
            f.severity.label().get(lang),
            f.rule_id,
            f.file,
            f.line
        )
    }

    fn select(&mut self, i: usize) {
        let n = self.findings().len();
        let i = i.min(n.saturating_sub(1));
        if i != self.selected {
            self.selected = i;
            self.detail_scroll = 0;
            // A preview belongs to the finding it was made for.
            self.preview = None;
            self.diff_scroll = 0;
        }
        self.say(self.position());
    }

    fn scroll(&mut self, down: bool, by: usize) {
        let by = by as u16;
        match self.focus {
            Pane::List => {
                let i = if down {
                    self.selected.saturating_add(by as usize)
                } else {
                    self.selected.saturating_sub(by as usize)
                };
                self.select(i);
            }
            Pane::Detail => {
                self.detail_scroll = if down {
                    self.detail_scroll.saturating_add(by)
                } else {
                    self.detail_scroll.saturating_sub(by)
                }
            }
            Pane::Diff => {
                self.diff_scroll = if down {
                    self.diff_scroll.saturating_add(by)
                } else {
                    self.diff_scroll.saturating_sub(by)
                }
            }
        }
    }

    /// `c` / `C`: all categories, then each one with findings, and round.
    fn cycle_filter(&mut self, forward: bool) {
        let lang = self.lang;
        let rows: Vec<CategoryRow> = self
            .categories()
            .into_iter()
            .filter(|r| r.findings > 0)
            .collect();
        let mut stops: Vec<Option<Category>> = vec![None];
        stops.extend(rows.iter().map(|r| Some(r.category)));
        let at = stops.iter().position(|s| *s == self.filter).unwrap_or(0) as isize;
        let by = if forward { 1 } else { -1 };
        self.filter = stops[(at + by).rem_euclid(stops.len() as isize) as usize];
        self.selected = 0;
        self.detail_scroll = 0;
        self.preview = None;
        self.diff_scroll = 0;
        self.focus = Pane::List;
        let n = self.findings().len();
        let what = match self
            .filter
            .and_then(|c| rows.iter().find(|r| r.category == c))
        {
            Some(r) => format!(
                "{}: {} · {} {} · {}",
                t(lang, "Category", "Categoria"),
                r.category.label().get(lang),
                t(lang, "score", "nota"),
                r.score,
                count(lang, n)
            ),
            None => format!(
                "{} · {}",
                t(lang, "All categories", "Todas as categorias"),
                count(lang, n)
            ),
        };
        self.say(what);
    }

    fn focus_on(&mut self, p: Pane) {
        self.focus = p;
        let name = match p {
            Pane::List => t(self.lang, "Findings", "Achados"),
            Pane::Detail => t(self.lang, "Detail", "Detalhe"),
            Pane::Diff => t(self.lang, "Fix", "Correção"),
        };
        self.say(format!("{}: {name}", t(self.lang, "Panel", "Painel")));
    }

    /// Handles one key press. Slow work comes back as a [`Job`].
    pub fn key(&mut self, key: KeyEvent) -> Option<Job> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(key.code, KeyCode::Char('c')) {
            self.quit = true;
            return None;
        }
        if self.help {
            // Any key closes the help.
            self.help = false;
            self.say(self.position());
            return None;
        }
        if self.preview.is_some() {
            match key.code {
                KeyCode::Char('y') | KeyCode::Char('s') | KeyCode::Enter => {
                    return Some(Job::Apply)
                }
                KeyCode::Char('n') | KeyCode::Esc => {
                    self.preview = None;
                    self.diff_scroll = 0;
                    self.focus = Pane::List;
                    self.say(t(
                        self.lang,
                        "Fix cancelled; nothing was written.",
                        "Correção cancelada; nada foi gravado.",
                    ));
                    return None;
                }
                _ => {}
            }
        }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Char('?') => {
                self.help = true;
                self.say(t(
                    self.lang,
                    "Help. Any key closes it.",
                    "Ajuda. Qualquer tecla fecha.",
                ));
            }
            KeyCode::Char('d') if ctrl => self.scroll(true, PAGE),
            KeyCode::Char('u') if ctrl => self.scroll(false, PAGE),
            KeyCode::Char('j') | KeyCode::Down => self.scroll(true, 1),
            KeyCode::Char('k') | KeyCode::Up => self.scroll(false, 1),
            KeyCode::PageDown => self.scroll(true, PAGE),
            KeyCode::PageUp => self.scroll(false, PAGE),
            KeyCode::Char('n') => self.select(self.selected.saturating_add(1)),
            KeyCode::Char('N') | KeyCode::Char('p') => self.select(self.selected.saturating_sub(1)),
            KeyCode::Char('g') | KeyCode::Home => match self.focus {
                Pane::List => self.select(0),
                Pane::Detail => self.detail_scroll = 0,
                Pane::Diff => self.diff_scroll = 0,
            },
            KeyCode::Char('G') | KeyCode::End => {
                if self.focus == Pane::List {
                    self.select(usize::MAX)
                } else {
                    self.scroll(true, u16::MAX as usize)
                }
            }
            KeyCode::Tab | KeyCode::Char('l') | KeyCode::Right => self.focus_on(self.focus.step(1)),
            KeyCode::BackTab | KeyCode::Char('h') | KeyCode::Left => {
                self.focus_on(self.focus.step(-1))
            }
            KeyCode::Char('1') => self.focus_on(Pane::List),
            KeyCode::Char('2') => self.focus_on(Pane::Detail),
            KeyCode::Char('3') => self.focus_on(Pane::Diff),
            KeyCode::Enter if self.focus == Pane::List => self.focus_on(Pane::Detail),
            KeyCode::Char('f') => {
                if self.selected().is_some() {
                    return Some(Job::Preview);
                }
            }
            KeyCode::Char('F') => {
                if !self.report.findings.is_empty() {
                    return Some(Job::PreviewAll);
                }
            }
            KeyCode::Char('c') => self.cycle_filter(true),
            KeyCode::Char('C') => self.cycle_filter(false),
            KeyCode::Char('u') => return Some(Job::Undo),
            KeyCode::Char('r') => return Some(Job::Rescan),
            _ => {}
        }
        None
    }

    /// What the status line says while a job runs.
    pub fn busy(&mut self, job: Job) {
        let lang = self.lang;
        self.say(match job {
            Job::Preview => t(
                lang,
                "Planning the fix and re-scanning with it…",
                "Planejando a correção e revarrendo com ela…",
            ),
            Job::PreviewAll => t(
                lang,
                "Planning every fix and re-scanning with them…",
                "Planejando todas as correções e revarrendo com elas…",
            ),
            Job::Apply => t(lang, "Writing the fix…", "Gravando a correção…"),
            Job::Undo => t(
                lang,
                "Undoing the last fix…",
                "Desfazendo a última correção…",
            ),
            Job::Rescan => t(lang, "Scanning…", "Varrendo…"),
        });
    }

    pub fn run(&mut self, job: Job) {
        match job {
            Job::Preview => self.plan_fix(),
            Job::PreviewAll => self.plan_all(),
            Job::Apply => self.apply_fix(),
            Job::Undo => self.undo(),
            Job::Rescan => {
                if self.rescan_now() {
                    let n = self.report.findings.len();
                    self.say(format!(
                        "{} {}",
                        t(self.lang, "Scanned again:", "Varrido de novo:"),
                        count(self.lang, n)
                    ));
                }
            }
        }
    }

    fn plan_fix(&mut self) {
        let lang = self.lang;
        let Some(f) = self.selected().cloned() else {
            return;
        };
        let sel = Selection {
            rules: Vec::new(),
            fingerprints: vec![f.fingerprint.clone()],
        };
        let planned = fix::plan_selection(&self.root, &self.report, &sel)
            .and_then(|plan| plan.check(&self.root).map(|()| plan));
        let plan = match planned {
            Ok(p) => p,
            Err(e) => return self.warn(format!("{} {e:#}", t(lang, "No fix:", "Sem correção:"))),
        };
        if plan.is_empty() {
            return self.warn(format!(
                "{} {}",
                f.rule_id,
                t(
                    lang,
                    "has no automatic fix here; the detail panel says how to fix it by hand.",
                    "não tem correção automática aqui; o painel de detalhe diz como corrigir à mão.",
                )
            ));
        }
        let v = match fix::verify(&self.root, &self.report, &plan, &ScanOptions::new()) {
            Ok(v) => v,
            Err(e) => {
                return self.warn(format!(
                    "{} {e:#}",
                    t(
                        lang,
                        "Could not verify the fix:",
                        "Não deu para verificar a correção:"
                    )
                ))
            }
        };
        let gone = |fp: &String| !v.after.findings.iter().any(|a| &a.fingerprint == fp);
        let closed = plan.targeted.iter().filter(|fp| gone(fp)).count();
        let new = v
            .after
            .findings
            .iter()
            .filter(|a| {
                !self
                    .report
                    .findings
                    .iter()
                    .any(|b| b.fingerprint == a.fingerprint)
            })
            .count();
        let files = plan.patches.len();
        let targeted = plan.targeted.len();
        self.preview = Some(Preview {
            plan,
            fingerprint: f.fingerprint,
            targeted,
            closed,
            new,
            grades: None,
        });
        self.diff_scroll = 0;
        self.focus = Pane::Diff;
        let changed = match (lang, files) {
            (Lang::En, 1) => "1 file".to_string(),
            (Lang::En, n) => format!("{n} files"),
            (Lang::Pt, 1) => "1 arquivo".to_string(),
            (Lang::Pt, n) => format!("{n} arquivos"),
        };
        self.say(format!(
            "{} {closed}/{targeted} ({changed}). {}",
            t(
                lang,
                "Fix preview: the re-scan closes",
                "Prévia da correção: a revarredura fecha"
            ),
            t(lang, "Apply? y yes, n no.", "Aplicar? s sim, n não.")
        ));
    }

    /// `F`: every automatic fix in one plan (`fix::plan_all`), with the
    /// grade it leads to; refused on a conflict or a fix that does not prove
    /// itself.
    fn plan_all(&mut self) {
        let lang = self.lang;
        let all = match fix::plan_all(&self.root, &self.report, &ScanOptions::new(), &|_| {}) {
            Ok(a) => a,
            Err(e) => return self.warn(format!("{} {e:#}", t(lang, "No fix:", "Sem correção:"))),
        };
        if all.plan.is_empty() {
            return self.warn(t(
                lang,
                "Nothing to fix automatically here; the detail panel says how to fix each one by hand.",
                "Nada para corrigir automaticamente aqui; o painel de detalhe diz como corrigir cada um à mão.",
            ));
        }
        if !all.ready() {
            return self.warn(format!(
                "{} {} {}, {} {}, {} {}. {}",
                t(
                    lang,
                    "Not offered as one fix:",
                    "Não dá para corrigir tudo de uma vez:"
                ),
                all.plan.conflicts.len(),
                t(lang, "conflict(s)", "conflito(s)"),
                all.still_open.len(),
                t(lang, "would stay open", "continuariam abertos"),
                all.introduced.len(),
                t(lang, "new", "novos"),
                t(
                    lang,
                    "Fix them one at a time with f.",
                    "Corrija um por vez com f."
                ),
            ));
        }
        if let Err(e) = all.plan.check(&self.root) {
            return self.warn(format!("{} {e:#}", t(lang, "No fix:", "Sem correção:")));
        }
        let grade = |s: &lockpick_engine::model::Scorecard| {
            format!("{} {}", s.grade.unwrap_or("-"), s.overall.unwrap_or(0))
        };
        let grades = (grade(&all.before), grade(&all.predicted));
        let files = all.plan.patches.len();
        let targeted = all.plan.targeted.len();
        self.say(format!(
            "{} {files} {}, {} {} → {}. {}",
            t(lang, "Fix everything:", "Corrigir tudo:"),
            t(lang, "file(s)", "arquivo(s)"),
            t(lang, "grade", "nota"),
            grades.0,
            grades.1,
            t(lang, "Apply? y yes, n no.", "Aplicar? s sim, n não.")
        ));
        self.preview = Some(Preview {
            plan: all.plan,
            fingerprint: String::new(),
            targeted,
            closed: targeted - all.still_open.len(),
            new: all.introduced.len(),
            grades: Some(grades),
        });
        self.diff_scroll = 0;
        self.focus = Pane::Diff;
    }

    fn apply_fix(&mut self) {
        let lang = self.lang;
        let Some(p) = self.preview.take() else {
            return;
        };
        self.diff_scroll = 0;
        self.focus = Pane::List;
        // Re-checked right before writing: the files may have changed while
        // the preview was on screen.
        let written = p
            .plan
            .check(&self.root)
            .and_then(|()| p.plan.apply_with_backup(&self.root));
        let backup = match written {
            Ok(id) => id,
            Err(e) => {
                return self.warn(format!(
                    "{} {e:#}",
                    t(lang, "Nothing was written:", "Nada foi gravado:")
                ))
            }
        };
        self.fixes += 1;
        let before = self.report.findings.len();
        if !self.rescan_now() {
            return;
        }
        let left = self.report.findings.len();
        let still = self
            .report
            .findings
            .iter()
            .any(|f| f.fingerprint == p.fingerprint);
        let files: Vec<&str> = p.plan.patches.iter().map(|x| x.file.as_str()).collect();
        // What matters first: the status line may be cut on a narrow screen.
        let mut text = format!(
            "{} {} {}",
            t(lang, "Fixed (u undoes).", "Corrigido (u desfaz)."),
            count(lang, left),
            t(lang, "left", "restantes"),
        );
        if before > left {
            text.push_str(&format!(" (-{})", before - left));
        }
        text.push_str(&format!(
            ". {} {}. {} {backup}.",
            t(lang, "Wrote", "Gravado"),
            files.join(", "),
            t(lang, "Backup", "Backup"),
        ));
        if still {
            self.warn(format!(
                "{text} {}",
                t(
                    lang,
                    "The finding is still there: see the detail panel.",
                    "O achado continua lá: veja o painel de detalhe.",
                )
            ));
        } else {
            self.say(text);
        }
        for n in p.plan.notes.iter().take(1) {
            self.status
                .push_str(&format!(" {}: {}", n.rule_id, n.text.get(lang)));
        }
    }

    fn undo(&mut self) {
        let lang = self.lang;
        self.preview = None;
        match fix::undo(&self.root) {
            Ok(Some((id, files))) => {
                self.fixes = self.fixes.saturating_sub(1);
                if self.rescan_now() {
                    let n = self.report.findings.len();
                    self.say(format!(
                        "{} {id}: {}. {}",
                        t(lang, "Undid fix", "Correção desfeita"),
                        files.join(", "),
                        count(lang, n)
                    ));
                }
            }
            Ok(None) => self.say(t(
                lang,
                "Nothing to undo: no fix written yet.",
                "Nada para desfazer: nenhuma correção gravada ainda.",
            )),
            Err(e) => self.warn(format!("{} {e:#}", t(lang, "Not undone:", "Não desfeito:"))),
        }
    }

    /// Scans again and keeps the cursor on the same finding when it is still
    /// there, else on the one that took its place (the next one).
    fn rescan_now(&mut self) -> bool {
        let keep = self.selected().map(|f| f.fingerprint.clone());
        match (self.rescan)() {
            Ok(mut r) => {
                sort(&mut r);
                self.report = r;
                let i = keep
                    .and_then(|fp| self.findings().iter().position(|f| f.fingerprint == fp))
                    .unwrap_or(self.selected);
                self.selected = i.min(self.findings().len().saturating_sub(1));
                self.detail_scroll = 0;
                true
            }
            Err(e) => {
                self.warn(format!(
                    "{} {e:#}",
                    t(self.lang, "The scan failed:", "A varredura falhou:")
                ));
                false
            }
        }
    }
}

fn count(lang: Lang, n: usize) -> String {
    match (lang, n) {
        (Lang::En, 1) => "1 finding".into(),
        (Lang::En, n) => format!("{n} findings"),
        (Lang::Pt, 1) => "1 achado".into(),
        (Lang::Pt, n) => format!("{n} achados"),
    }
}

/// Worst first, then by place.
fn sort(r: &mut Report) {
    r.findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });
}
