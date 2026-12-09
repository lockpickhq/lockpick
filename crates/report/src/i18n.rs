// SPDX-License-Identifier: AGPL-3.0-only
//! The renderer's own words, in the report's language. The findings arrive
//! already written in that language (`Report::lang`); this is everything
//! around them.

use lockpick_report_schema::{Category, Confidence, Severity, SkipReason};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Pt,
}

impl Lang {
    /// `pt`, `pt-BR`, `pt_BR` read as Portuguese; anything else as English.
    pub fn parse(code: &str) -> Lang {
        if code.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("pt")) {
            Lang::Pt
        } else {
            Lang::En
        }
    }

    /// The value of `<html lang>` and of the PDF's language.
    pub fn tag(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Pt => "pt-BR",
        }
    }

    pub fn severity(self, s: Severity) -> &'static str {
        match (self, s) {
            (Lang::En, Severity::Critical) => "Critical",
            (Lang::En, Severity::High) => "High",
            (Lang::En, Severity::Medium) => "Medium",
            (Lang::En, Severity::Low) => "Low",
            (Lang::En, Severity::Info) => "Info",
            (Lang::Pt, Severity::Critical) => "Crítica",
            (Lang::Pt, Severity::High) => "Alta",
            (Lang::Pt, Severity::Medium) => "Média",
            (Lang::Pt, Severity::Low) => "Baixa",
            (Lang::Pt, Severity::Info) => "Info",
        }
    }

    pub fn confidence(self, c: Confidence) -> &'static str {
        match (self, c) {
            (Lang::En, Confidence::High) => "high confidence",
            (Lang::En, Confidence::Medium) => "medium confidence",
            (Lang::En, Confidence::Low) => "low confidence",
            (Lang::Pt, Confidence::High) => "confiança alta",
            (Lang::Pt, Confidence::Medium) => "confiança média",
            (Lang::Pt, Confidence::Low) => "confiança baixa",
        }
    }

    /// Name and one line on what the category covers.
    pub fn category(self, c: Category) -> (&'static str, &'static str) {
        match (self, c) {
            (Lang::En, Category::Data) => ("Data", "Who can read and write your database"),
            (Lang::En, Category::Secrets) => ("Secrets", "Keys and passwords out of place"),
            (Lang::En, Category::Auth) => ("Routes and auth", "Who can call what"),
            (Lang::En, Category::Payments) => ("Payments", "Prices, webhooks and checkout"),
            (Lang::En, Category::Dependencies) => {
                ("Dependencies", "Packages with known vulnerabilities")
            }
            (Lang::En, Category::Config) => ("Config", "What the server publishes and allows"),
            (Lang::En, Category::AiCost) => ("AI cost", "Routes that can run up your AI bill"),
            (Lang::En, Category::Privacy) => ("Privacy", "Personal data (LGPD)"),
            (Lang::En, Category::Other) => ("Other", "Everything else"),
            (Lang::Pt, Category::Data) => ("Dados", "Quem pode ler e gravar no seu banco"),
            (Lang::Pt, Category::Secrets) => ("Segredos", "Chaves e senhas fora do lugar"),
            (Lang::Pt, Category::Auth) => ("Rotas e acesso", "Quem pode chamar o quê"),
            (Lang::Pt, Category::Payments) => ("Pagamentos", "Preços, webhooks e checkout"),
            (Lang::Pt, Category::Dependencies) => ("Dependências", "Pacotes com falhas conhecidas"),
            (Lang::Pt, Category::Config) => ("Configuração", "O que o servidor publica e permite"),
            (Lang::Pt, Category::AiCost) => {
                ("Custo de IA", "Rotas que podem estourar a conta de IA")
            }
            (Lang::Pt, Category::Privacy) => ("Privacidade", "Dados pessoais (LGPD)"),
            (Lang::Pt, Category::Other) => ("Outros", "O restante"),
        }
    }

    pub fn skip_reason(self, r: SkipReason) -> &'static str {
        match (self, r) {
            (Lang::En, SkipReason::TooLarge) => "too large",
            (Lang::En, SkipReason::NotUtf8Name) => "name is not UTF-8",
            (Lang::En, SkipReason::Unreadable) => "could not be read",
            (Lang::En, SkipReason::PathTooLong) => "path too long",
            (Lang::En, SkipReason::WalkError) => "folder could not be listed",
            (Lang::En, SkipReason::Other) => "other",
            (Lang::Pt, SkipReason::TooLarge) => "grande demais",
            (Lang::Pt, SkipReason::NotUtf8Name) => "nome fora do UTF-8",
            (Lang::Pt, SkipReason::Unreadable) => "não deu para ler",
            (Lang::Pt, SkipReason::PathTooLong) => "caminho longo demais",
            (Lang::Pt, SkipReason::WalkError) => "pasta não pôde ser listada",
            (Lang::Pt, SkipReason::Other) => "outro",
        }
    }

    /// `1.234` in Portuguese, `1,234` in English.
    pub fn int(self, n: u64) -> String {
        let digits = n.to_string();
        let sep = match self {
            Lang::En => ',',
            Lang::Pt => '.',
        };
        let mut out = String::with_capacity(digits.len() + digits.len() / 3);
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                out.push(sep);
            }
            out.push(c);
        }
        out
    }

    /// Milliseconds as people read them: `84 ms`, `1,2 s`.
    pub fn duration(self, ms: u64) -> String {
        if ms < 1000 {
            return format!("{ms} ms");
        }
        let tenths = (ms + 50) / 100;
        let (whole, frac) = (tenths / 10, tenths % 10);
        match self {
            Lang::En => format!("{whole}.{frac} s"),
            Lang::Pt => format!("{whole},{frac} s"),
        }
    }

    /// `March 4, 2026` / `4 de março de 2026`.
    pub fn date(self, d: Date) -> String {
        const EN: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        const PT: [&str; 12] = [
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ];
        let m = usize::from(d.month - 1);
        match self {
            Lang::En => format!("{} {}, {}", EN[m], d.day, d.year),
            Lang::Pt => format!("{} de {} de {}", d.day, PT[m], d.year),
        }
    }

    pub fn words(self) -> &'static Words {
        match self {
            Lang::En => &EN,
            Lang::Pt => &PT,
        }
    }
}

/// A calendar date. The renderer never reads the clock: the caller passes the
/// scan date, so the same input renders the same bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl Date {
    pub fn new(year: u16, month: u8, day: u8) -> Option<Date> {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        (1..=days)
            .contains(&day)
            .then_some(Date { year, month, day })
    }

    /// The UTC date `secs` seconds after 1970-01-01, for callers that turn a
    /// timestamp into the scan date. `None` before 1970 or after 9999.
    pub fn from_unix(secs: u64) -> Option<Date> {
        // Howard Hinnant's days_from_civil, inverted.
        let z = (secs / 86_400) as i64 + 719_468;
        let era = z / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let year = yoe + era * 400 + i64::from(month <= 2);
        Date::new(u16::try_from(year).ok().filter(|y| *y <= 9999)?, month, day)
    }

    /// Parses `2026-03-04`.
    pub fn parse_iso(s: &str) -> Option<Date> {
        let mut p = s.split('-');
        let (y, m, d) = (p.next()?, p.next()?, p.next()?);
        if p.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
            return None;
        }
        Date::new(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)
    }

    /// `2026-03-04`.
    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Fixed texts. Sentences with numbers are functions in `model.rs`.
#[derive(Debug, serde::Serialize)]
pub struct Words {
    pub report: &'static str,
    pub report_for: &'static str,
    pub prepared_by: &'static str,
    pub prepared_for: &'static str,
    pub score: &'static str,
    pub overall: &'static str,
    pub summary: &'static str,
    pub severities: &'static str,
    pub categories: &'static str,
    pub start_here: &'static str,
    pub findings: &'static str,
    pub index: &'static str,
    pub rule: &'static str,
    pub locations: &'static str,
    pub what: &'static str,
    pub attack: &'static str,
    pub fix: &'static str,
    pub where_: &'static str,
    pub proof: &'static str,
    pub why_found: &'static str,
    pub refs: &'static str,
    pub autofix: &'static str,
    pub manual: &'static str,
    pub browser: &'static str,
    pub fixed: &'static str,
    pub fixed_note: &'static str,
    pub appendix: &'static str,
    pub technical: &'static str,
    pub skipped: &'static str,
    pub skipped_note: &'static str,
    pub hidden: &'static str,
    pub hidden_note: &'static str,
    pub notices: &'static str,
    pub attestation: &'static str,
    pub attestation_note: &'static str,
    pub tool: &'static str,
    pub rules_digest: &'static str,
    pub schema: &'static str,
    pub folder: &'static str,
    pub markers: &'static str,
    pub files_scanned: &'static str,
    pub rules_run: &'static str,
    pub duration: &'static str,
    pub sql_files: &'static str,
    pub tables: &'static str,
    pub packages: &'static str,
    pub advisory_base: &'static str,
    pub base_bundled: &'static str,
    pub base_downloaded: &'static str,
    pub date: &'static str,
    pub clean_note: &'static str,
    pub empty_title: &'static str,
    pub empty_note: &'static str,
    pub no_findings: &'static str,
    pub method: &'static str,
    pub method_note: &'static str,
    pub generated: &'static str,
    pub page: &'static str,
    pub contents: &'static str,
    pub none: &'static str,
}

static EN: Words = Words {
    report: "Security report",
    report_for: "Security report for",
    prepared_by: "Prepared by",
    prepared_for: "for",
    score: "score",
    overall: "Overall score",
    summary: "Summary",
    severities: "By severity",
    categories: "Score by category",
    start_here: "Start here",
    findings: "Findings",
    index: "Index",
    rule: "Rule",
    locations: "locations",
    what: "What is wrong",
    attack: "How an attacker would use it",
    fix: "How to fix",
    where_: "Where",
    proof: "The proof",
    why_found: "Why is this a finding?",
    refs: "Learn more",
    autofix: "automatic fix",
    manual: "needs a person",
    browser: "ships to the browser",
    fixed: "Fixed and verified",
    fixed_note: "Each of these was fixed and then confirmed gone by a new scan of the files on disk.",
    appendix: "Appendix",
    technical: "Technical details",
    skipped: "Files not scanned",
    skipped_note: "The scan never stops for one file: these were left out, and why.",
    hidden: "Hidden by the project's settings",
    hidden_note: "lockpick.toml accepts these risks until the date shown, or ignores these paths. What they hide is not in this report nor in the score.",
    notices: "About this scan",
    attestation: "Attestation",
    attestation_note: "Digest of the signed statement for this scan. Anyone can check it against the transparency log.",
    tool: "Tool",
    rules_digest: "Rule set",
    schema: "Format",
    folder: "Folder",
    markers: "Project markers",
    files_scanned: "Files scanned",
    rules_run: "Rules run",
    duration: "Scan time",
    sql_files: "SQL files",
    tables: "Tables",
    packages: "Packages",
    advisory_base: "Advisory base (OSV)",
    base_bundled: "built in, most used packages",
    base_downloaded: "full",
    date: "Date",
    clean_note: "A clean scan is good news, not a guarantee: Lockpick checks the mistakes AI-built apps make most often.",
    empty_title: "Nothing to scan here",
    empty_note: "This folder has no project files (no package.json, SQL, config or code), so it gets no score.",
    no_findings: "No findings.",
    method: "How to read this report",
    method_note: "Each category goes from 0 to 100. The first finding of a severity weighs the most and the next ones a little less, so every fix moves the score. The overall score is the weighted mean of the categories, capped at the worst one plus 25.",
    generated: "Generated locally by",
    page: "Page",
    contents: "Contents",
    none: "none",
};

static PT: Words = Words {
    report: "Laudo de segurança",
    report_for: "Laudo de segurança de",
    prepared_by: "Preparado por",
    prepared_for: "para",
    score: "nota",
    overall: "Nota geral",
    summary: "Resumo",
    severities: "Por gravidade",
    categories: "Nota por categoria",
    start_here: "Por onde começar",
    findings: "Achados",
    index: "Índice",
    rule: "Regra",
    locations: "locais",
    what: "O que está errado",
    attack: "Como um invasor usaria",
    fix: "Como corrigir",
    where_: "Onde",
    proof: "A prova",
    why_found: "Por que isso é um achado?",
    refs: "Saiba mais",
    autofix: "correção automática",
    manual: "precisa de uma pessoa",
    browser: "vai para o navegador",
    fixed: "Corrigido e verificado",
    fixed_note: "Cada item foi corrigido e depois confirmado por uma nova varredura dos arquivos no disco.",
    appendix: "Apêndice",
    technical: "Detalhes técnicos",
    skipped: "Arquivos não varridos",
    skipped_note: "A varredura nunca para por causa de um arquivo: estes ficaram de fora, e o motivo.",
    hidden: "Ocultos pela configuração do projeto",
    hidden_note: "O lockpick.toml aceita estes riscos até a data indicada, ou ignora estes caminhos. O que eles ocultam não está neste relatório nem na nota.",
    notices: "Sobre esta varredura",
    attestation: "Atestado",
    attestation_note: "Resumo da declaração assinada desta varredura. Qualquer pessoa pode conferi-la no registro público de transparência.",
    tool: "Ferramenta",
    rules_digest: "Conjunto de regras",
    schema: "Formato",
    folder: "Pasta",
    markers: "Marcadores de projeto",
    files_scanned: "Arquivos varridos",
    rules_run: "Regras rodadas",
    duration: "Tempo de varredura",
    sql_files: "Arquivos SQL",
    tables: "Tabelas",
    packages: "Pacotes",
    advisory_base: "Base de alertas (OSV)",
    base_bundled: "embutida, pacotes mais usados",
    base_downloaded: "completa",
    date: "Data",
    clean_note: "Varredura limpa é boa notícia, não garantia: o Lockpick confere os erros que apps feitos com IA mais cometem.",
    empty_title: "Nada para varrer aqui",
    empty_note: "Esta pasta não tem arquivos de projeto (nenhum package.json, SQL, configuração ou código), então não recebe nota.",
    no_findings: "Nenhum achado.",
    method: "Como ler este laudo",
    method_note: "Cada categoria vai de 0 a 100. O primeiro achado de uma gravidade pesa mais e os seguintes um pouco menos, então toda correção move a nota. A nota geral é a média ponderada das categorias, com teto na pior delas mais 25.",
    generated: "Gerado localmente pelo",
    page: "Página",
    contents: "Sumário",
    none: "nenhum",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_dates() {
        assert_eq!(Lang::Pt.int(1234567), "1.234.567");
        assert_eq!(Lang::En.int(999), "999");
        assert_eq!(Lang::En.int(1000), "1,000");
        assert_eq!(Lang::Pt.duration(1234), "1,2 s");
        assert_eq!(Lang::En.duration(84), "84 ms");
        let d = Date::new(2026, 3, 4).unwrap();
        assert_eq!(Lang::Pt.date(d), "4 de março de 2026");
        assert_eq!(Lang::En.date(d), "March 4, 2026");
        assert_eq!(d.iso(), "2026-03-04");
        assert!(Date::new(2026, 2, 29).is_none());
        assert!(Date::new(2028, 2, 29).is_some());
        assert!(Date::new(2026, 13, 1).is_none());
    }

    #[test]
    fn dates_from_timestamps_and_text() {
        assert_eq!(Date::from_unix(0), Date::new(1970, 1, 1));
        assert_eq!(Date::from_unix(951_782_400), Date::new(2000, 2, 29));
        assert_eq!(
            Date::from_unix(1_772_582_400 + 86_399),
            Date::new(2026, 3, 4)
        );
        assert_eq!(Date::from_unix(u64::MAX), None);
        assert_eq!(Date::parse_iso("2026-03-04"), Date::new(2026, 3, 4));
        for bad in ["2026-3-4", "2026-02-30", "2026-03-04-1", "x", ""] {
            assert_eq!(Date::parse_iso(bad), None, "{bad}");
        }
    }

    #[test]
    fn language_codes() {
        assert_eq!(Lang::parse("pt-BR"), Lang::Pt);
        assert_eq!(Lang::parse("PT"), Lang::Pt);
        assert_eq!(Lang::parse("en"), Lang::En);
        assert_eq!(Lang::parse(""), Lang::En);
    }
}
