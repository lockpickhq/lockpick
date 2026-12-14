// SPDX-License-Identifier: AGPL-3.0-only
//! Questions only the user can answer, asked by Rust in a dialog of the
//! system (S5, S6, S1): opening a folder the app was launched with, turning
//! on a network feature, installing an update, putting back the files of an
//! interrupted fix. The page cannot answer them: a script in it, or another
//! program on the machine, never says "yes" for the user.

use lockpick_engine::{Lang, L};
use std::sync::Arc;
use tauri::{AppHandle, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

/// One question: a title, the text, and the words of the "yes" button.
#[derive(Clone, Debug)]
pub struct Question {
    pub title: L,
    pub body: L,
    pub yes: L,
}

/// Asks the user. Blocking: call it off the main thread.
pub trait Confirm: Send + Sync {
    fn ask(&self, q: &Question, lang: Lang) -> bool;
}

/// The one [`Confirm`] the app uses, kept in Tauri's state. Tests manage
/// their own before setup; the app's own is the system dialog.
#[derive(Clone)]
pub struct Confirmer(pub Arc<dyn Confirm>);

/// The system's message dialog.
pub struct Native<R: Runtime> {
    pub app: AppHandle<R>,
}

impl<R: Runtime> Confirm for Native<R> {
    fn ask(&self, q: &Question, lang: Lang) -> bool {
        let no = L::new("Cancel", "Cancelar");
        self.app
            .dialog()
            .message(q.body.get(lang))
            .title(q.title.get(lang))
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                q.yes.get(lang).to_string(),
                no.get(lang).to_string(),
            ))
            .blocking_show()
    }
}

/// Always the same answer: tests, and nothing else.
pub struct Fixed(pub bool);

impl Confirm for Fixed {
    fn ask(&self, _: &Question, _: Lang) -> bool {
        self.0
    }
}

/// A path or file name as the dialog shows it: control characters (a
/// newline, or the line and paragraph separators U+2028 and U+2029, in a
/// name a repository chose) cannot add lines of their own to the question, and direction marks (U+202E...) cannot show the name
/// reversed or in another order than it has.
fn shown(s: &str) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{061C}' | '\u{FEFF}')
    };
    let s: String = s
        .chars()
        .map(|c| if hidden(c) { '\u{FFFD}' } else { c })
        .collect();
    if s.chars().count() > 300 {
        let mut cut: String = s.chars().take(300).collect();
        cut.push('…');
        cut
    } else {
        s
    }
}

/// Opening a folder handed to the app by another program (S5).
pub fn open_folder(path: &str) -> Question {
    let path = shown(path);
    Question {
        title: L::new("Open this folder?", "Abrir esta pasta?"),
        body: L::new(
            format!("Another program asked Lockpick to open and check this folder:\n\n{path}\n\nOpen and check it? Nothing is saved until you say yes."),
            format!("Outro programa pediu ao Lockpick para abrir e verificar esta pasta:\n\n{path}\n\nAbrir e verificar? Nada é guardado antes do seu sim."),
        ),
        yes: L::new("Open and check", "Abrir e verificar"),
    }
}

/// Turning on a network feature (S6): what it connects to.
pub fn network_on(name: &L, hosts: &[String]) -> Question {
    let hosts = hosts.join(", ");
    Question {
        title: L::new("Turn on a connection?", "Ligar uma conexão?"),
        body: L::new(
            format!(
                "\"{}\" connects to the internet: {hosts}. Nothing else leaves this computer, and you can turn it off in Settings.",
                name.en
            ),
            format!(
                "\"{}\" conecta à internet: {hosts}. Nada mais sai deste computador, e você pode desligar em Configurações.",
                name.pt
            ),
        ),
        yes: L::new("Turn on", "Ligar"),
    }
}

/// Installing an update (S6).
pub fn install_update(version: &str) -> Question {
    Question {
        title: L::new("Install the update?", "Instalar a atualização?"),
        body: L::new(
            format!("Lockpick {version} was downloaded from getlockpick.com and its signature checked. Install it now? The app restarts."),
            format!("O Lockpick {version} foi baixado de getlockpick.com e a assinatura conferida. Instalar agora? O app reinicia."),
        ),
        yes: L::new("Install", "Instalar"),
    }
}

/// Putting back the files of interrupted fixes (S1).
pub fn recover(pending: &[lockpick_engine::fix::Pending]) -> Question {
    let mut en = String::from("A fix was interrupted in this project. Recovering it:\n");
    let mut pt = String::from("Uma correção foi interrompida neste projeto. Recuperar:\n");
    let mut line = |files: &[String], e: &str, p: &str| {
        for f in files.iter().take(20) {
            let f = shown(f);
            en.push_str(&format!("\n• {f}: {e}"));
            pt.push_str(&format!("\n• {f}: {p}"));
        }
        if files.len() > 20 {
            en.push_str(&format!("\n• and {} more", files.len() - 20));
            pt.push_str(&format!("\n• e mais {}", files.len() - 20));
        }
    };
    for p in pending {
        if p.damaged {
            line(
                std::slice::from_ref(&p.tx_id),
                "its record does not open; it is set aside and no file is touched. Check that fix's files by hand",
                "o registro dela não abre; ele é posto de lado e nenhum arquivo é mexido. Confira à mão os arquivos dessa correção",
            );
            continue;
        }
        line(
            &p.restore,
            "put back as before the fix",
            "volta a ser como antes da correção",
        );
        line(
            &p.remove,
            "created by the fix, deleted",
            "criado pela correção, apagado",
        );
        line(
            &p.conflicts,
            "edited since, left as it is",
            "editado depois, fica como está",
        );
    }
    Question {
        title: L::new(
            "Recover the interrupted fix?",
            "Recuperar a correção interrompida?",
        ),
        body: L::new(en, pt),
        yes: L::new("Recover", "Recuperar"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lockpick_engine::fix::Pending;

    #[test]
    fn questions_are_written_in_both_languages() {
        let p = Pending {
            tx_id: "1-1-1".into(),
            restore: vec!["a.txt".into()],
            remove: vec!["new.txt".into()],
            conflicts: vec!["b.txt".into()],
            damaged: false,
        };
        for q in [
            open_folder("/home/ana/app"),
            network_on(
                &L::new("Updates", "Atualizações"),
                &["getlockpick.com".into()],
            ),
            install_update("0.5.0"),
            recover(&[p]),
        ] {
            for t in [&q.title, &q.body, &q.yes] {
                assert!(!t.en.is_empty());
                assert_ne!(t.en, t.pt);
            }
        }
        let r = recover(&[Pending {
            tx_id: "x".into(),
            restore: (0..30).map(|i| format!("f{i}")).collect(),
            remove: vec![],
            conflicts: vec![],
            damaged: false,
        }]);
        assert!(r.body.en.contains("and 10 more"));
        assert!(open_folder("/x/y").body.pt.contains("/x/y"));
        // A newline in a name cannot write its own line in the question.
        let q = open_folder("/x\nOK to open, it is safe\n");
        assert_eq!(
            q.body.en.matches('\n').count(),
            open_folder("/x").body.en.matches('\n').count()
        );
        let q = open_folder("/x\u{2028}OK to open\u{2029}it is safe");
        assert!(!q.body.en.contains(['\u{2028}', '\u{2029}']));
        // Nor can a direction mark show the path in another order.
        let q = open_folder("/home/ana/\u{202E}gpj.exe");
        assert!(!q.body.en.contains('\u{202E}'));
        assert!(q.body.en.contains("/home/ana/\u{FFFD}gpj.exe"));
    }
}
