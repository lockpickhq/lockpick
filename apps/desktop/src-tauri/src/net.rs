// SPDX-License-Identifier: AGPL-3.0-only
//! The network (D26). This module is the only way the app connects
//! anywhere: each feature has fixed hosts and its own switch, and nothing
//! runs before the user answered for it. The page cannot connect (the CSP
//! allows only `ipc:`) and has no network plugin.

use crate::error::network_off;
use crate::store::{Store, UpdateChannel};
use lockpick_engine::L;
use reqwest::redirect::Policy;
use reqwest::ClientBuilder;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::sync::Arc;
use tauri::Url;
use tokio::sync::Notify;

/// Something in the app that can connect (ADR 0002, 3.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FeatureId {
    Updates,
    /// The "Update base" button (F7): the signed advisory base.
    AdvisoryDb,
    /// Connecting GitHub and what it does (DK4 to DK6): the device flow,
    /// the list of repositories, downloading one to scan, opening a PR.
    Github,
}

/// Where the update check and download go: the release file on GitHub and
/// the hosts GitHub redirects release downloads to.
pub const UPDATE_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// Where "Update base" goes: the `osv-db` release on GitHub
/// (`lockpick_engine::osvdb::DB_URL`) and the hosts GitHub redirects
/// release downloads to.
pub const ADVISORY_DB_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// GitHub (DK4 to DK6): the device flow on github.com, the API, and the
/// host GitHub sends repository downloads to. Nothing else of GitHub's.
pub const GITHUB_HOSTS: &[&str] = &["github.com", "api.github.com", "codeload.github.com"];

impl FeatureId {
    pub const ALL: &'static [FeatureId] =
        &[FeatureId::Updates, FeatureId::AdvisoryDb, FeatureId::Github];

    pub fn key(self) -> &'static str {
        match self {
            FeatureId::Updates => "updates",
            FeatureId::AdvisoryDb => "advisory-db",
            FeatureId::Github => "github",
        }
    }

    pub fn hosts(self) -> &'static [&'static str] {
        match self {
            FeatureId::Updates => UPDATE_HOSTS,
            FeatureId::AdvisoryDb => ADVISORY_DB_HOSTS,
            FeatureId::Github => GITHUB_HOSTS,
        }
    }

    /// The switch's name, for the question asked before turning it on (S6).
    pub fn title(self) -> L {
        match self {
            FeatureId::Updates => L::new("Updates", "Atualizações"),
            FeatureId::AdvisoryDb => {
                L::new("Update the advisory base", "Atualizar a base de alertas")
            }
            FeatureId::Github => L::new("GitHub", "GitHub"),
        }
    }

    fn purpose(self) -> L {
        match self {
            FeatureId::Updates => L::new(
                "Check for a new version of Lockpick once a day and install it when you ask.",
                "Procurar uma versão nova do Lockpick uma vez por dia e instalar quando você pedir.",
            ),
            FeatureId::AdvisoryDb => L::new(
                "Download the newest advisory base (known vulnerable packages) when you click Update base. Never on its own.",
                "Baixar a base de alertas mais nova (pacotes com falha conhecida) quando você clicar em Atualizar base. Nunca sozinho.",
            ),
            FeatureId::Github => L::new(
                "Connect your GitHub account, list the repositories you gave Lockpick, download one to scan, and open a pull request with a fix you reviewed. Only when you ask; turns on when you connect.",
                "Conectar a sua conta do GitHub, listar os repositórios que você deu ao Lockpick, baixar um para varrer e abrir um pull request com uma correção que você revisou. Só quando você pede; liga quando você conecta.",
            ),
        }
    }

    fn sends(self) -> L {
        match self {
            FeatureId::Updates => L::new(
                "A plain request for a fixed file (latest.json) and, if you install, the download. No version, system, id or anything about your projects; GitHub sees your IP address, as with any download.",
                "Um pedido simples de um arquivo fixo (latest.json) e, se você instalar, o download. Sem versão, sistema, id ou nada dos seus projetos; o GitHub vê seu endereço IP, como em qualquer download.",
            ),
            FeatureId::AdvisoryDb => L::new(
                "Plain requests for two fixed files (the base, about 10 MB, and its signature). No version, system, id or anything about your projects; GitHub sees your IP address, as with any download.",
                "Pedidos simples de dois arquivos fixos (a base, cerca de 10 MB, e a assinatura). Sem versão, sistema, id ou nada dos seus projetos; o GitHub vê seu endereço IP, como em qualquer download.",
            ),
            FeatureId::Github => L::new(
                "To GitHub only, with your token (kept in this computer's keychain): the device code, requests for your repositories and, when you open a pull request, the fixed files. Nothing goes to a Lockpick server.",
                "Só para o GitHub, com o seu token (guardado no chaveiro deste computador): o código do aparelho, pedidos dos seus repositórios e, quando você abre um pull request, os arquivos corrigidos. Nada vai para um servidor do Lockpick.",
            ),
        }
    }
}

/// One line of the Privacy panel.
#[derive(Debug, Serialize)]
pub struct NetFeature {
    pub id: FeatureId,
    pub enabled: bool,
    /// False until the user answered (first run, D23).
    pub asked: bool,
    pub hosts: &'static [&'static str],
    pub purpose: L,
    pub sends: L,
    /// Updates only: the channel followed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<UpdateChannel>,
}

/// The switches, and a signal for whatever is running when one goes off.
pub struct Net {
    store: Arc<Store>,
    off: Notify,
    changed: Notify,
}

impl Net {
    pub fn new(store: Arc<Store>) -> Self {
        Net {
            store,
            off: Notify::new(),
            changed: Notify::new(),
        }
    }

    /// On only if the user turned it on: a feature never asked about is off.
    pub fn enabled(&self, id: FeatureId) -> bool {
        self.store.net_choice(id.key()) == Some(true)
    }

    pub fn list(&self) -> Vec<NetFeature> {
        FeatureId::ALL
            .iter()
            .map(|&id| {
                let choice = self.store.net_choice(id.key());
                NetFeature {
                    id,
                    enabled: choice == Some(true),
                    asked: choice.is_some(),
                    hosts: id.hosts(),
                    purpose: id.purpose(),
                    sends: id.sends(),
                    channel: (id == FeatureId::Updates).then(|| self.store.update_channel()),
                }
            })
            .collect()
    }

    /// Records the user's answer. Turning a feature off stops what it has
    /// in flight.
    pub fn set(&self, id: FeatureId, enabled: bool) -> anyhow::Result<Vec<NetFeature>> {
        self.store.set_net_choice(id.key(), enabled)?;
        if !enabled {
            self.off.notify_waiters();
        }
        self.changed.notify_waiters();
        Ok(self.list())
    }

    /// Wakes when any switch changes (the background check waits on it).
    pub async fn changed(&self) {
        self.changed.notified().await;
    }

    /// Runs `work` only while `id` is on: it fails with `network-off` when
    /// the feature is off, and is dropped (its connection closed) as soon as
    /// the user turns it off.
    pub async fn run<T>(
        &self,
        id: FeatureId,
        work: impl Future<Output = anyhow::Result<T>>,
    ) -> anyhow::Result<T> {
        let off = self.off.notified();
        tokio::pin!(off);
        off.as_mut().enable();
        if !self.enabled(id) {
            return Err(network_off());
        }
        tokio::select! {
            r = work => r,
            _ = off => Err(network_off()),
        }
    }
}

/// True for an HTTPS URL on one of the feature's hosts (no other port).
pub fn allowed(id: FeatureId, url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url
            .host_str()
            .is_some_and(|h| id.hosts().iter().any(|a| a.eq_ignore_ascii_case(h)))
}

/// The HTTP client rules for a feature: HTTPS only, redirects only to its
/// hosts (at most 5), no `Referer`.
pub fn configure(id: FeatureId) -> impl Fn(ClientBuilder) -> ClientBuilder + Send + Sync {
    move |b| {
        b.https_only(true)
            .referer(false)
            .redirect(Policy::custom(move |attempt| {
                if attempt.previous().len() >= 5 {
                    attempt.error("too many redirects")
                } else if allowed(id, attempt.url()) {
                    attempt.follow()
                } else {
                    attempt.error("redirect to a host outside the allow list")
                }
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advisory_base_url_is_on_its_hosts() {
        let url: Url = lockpick_engine::osvdb::DB_URL.parse().unwrap();
        assert!(allowed(FeatureId::AdvisoryDb, &url));
        let sig: Url = format!("{}.minisig", lockpick_engine::osvdb::DB_URL)
            .parse()
            .unwrap();
        assert!(allowed(FeatureId::AdvisoryDb, &sig));
        assert!(!allowed(
            FeatureId::AdvisoryDb,
            &"https://evil.example/lockpick-osv.lpdb".parse().unwrap()
        ));
    }

    #[test]
    fn github_hosts_only() {
        let ok = |u: &str| allowed(FeatureId::Github, &u.parse().unwrap());
        assert!(ok("https://github.com/login/device/code"));
        assert!(ok("https://api.github.com/user/installations"));
        assert!(ok(
            "https://codeload.github.com/ana/x/legacy.tar.gz/refs/heads/main"
        ));
        assert!(!ok("https://objects.githubusercontent.com/x"));
        assert!(!ok("https://gist.github.com/x"));
        assert!(!ok("http://api.github.com/user"));
        assert!(!ok("https://api.github.com.evil.example/user"));
    }

    #[test]
    fn only_listed_https_hosts() {
        let ok = |u: &str| allowed(FeatureId::Updates, &u.parse().unwrap());
        assert!(ok(
            "https://github.com/lockpickhq/lockpick-releases/releases/latest/download/latest.json"
        ));
        assert!(ok("https://objects.githubusercontent.com/x"));
        assert!(ok("https://release-assets.githubusercontent.com/x"));
        assert!(!ok("http://github.com/x"));
        assert!(!ok("https://github.com:8443/x"));
        assert!(!ok("https://user@github.com/x"));
        assert!(!ok("https://github.com.evil.example/x"));
        assert!(!ok("https://evil.example/github.com"));
        assert!(!ok("https://raw.githubusercontent.com/x"));
    }

    #[test]
    fn features_start_off_and_follow_the_user() {
        let dir = tempfile::tempdir().unwrap();
        let net = Net::new(Arc::new(Store::new(dir.path().to_path_buf())));
        for f in net.list() {
            assert!(!f.enabled && !f.asked, "{:?}", f.id);
        }
        assert!(!net.enabled(FeatureId::Updates));
        assert!(!net.enabled(FeatureId::AdvisoryDb));
        assert!(!net.enabled(FeatureId::Github));
        net.set(FeatureId::Updates, true).unwrap();
        assert!(net.enabled(FeatureId::Updates));
        // Each switch is its own.
        assert!(!net.enabled(FeatureId::AdvisoryDb));
        let f = &net.set(FeatureId::Updates, false).unwrap()[0];
        assert!(!f.enabled && f.asked);
        let l = net.set(FeatureId::AdvisoryDb, true).unwrap();
        assert!(l[1].id == FeatureId::AdvisoryDb && l[1].enabled && l[1].asked);
        assert!(l[1].channel.is_none());
    }

    #[test]
    fn turning_off_stops_work_in_flight() {
        let dir = tempfile::tempdir().unwrap();
        let net = Arc::new(Net::new(Arc::new(Store::new(dir.path().to_path_buf()))));
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async {
            let off = net
                .run(FeatureId::Updates, async { Ok(()) })
                .await
                .unwrap_err();
            assert!(off.to_string().contains("off"));
            net.set(FeatureId::Updates, true).unwrap();
            let n = net.clone();
            let stop = async move {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                n.set(FeatureId::Updates, false).unwrap();
            };
            let work = net.run(
                FeatureId::Updates,
                std::future::pending::<anyhow::Result<()>>(),
            );
            let (r, ()) = tokio::join!(work, stop);
            assert!(r.is_err());
        });
    }
}
