// SPDX-License-Identifier: AGPL-3.0-only
//! GitHub (DK4): connecting with the device flow of the `lockpick-desktop`
//! GitHub App, and the list of the repositories the user gave it.
//!
//! Only the App's client id is in the binary, set when it is built
//! (`LOCKPICK_GITHUB_CLIENT_ID`); a client id is public, and there is no
//! client secret anywhere. A build without one says GitHub is not
//! available. The token goes from GitHub straight into the system keychain
//! and is read from there when needed: never into a file, never to the
//! page, never to a Lockpick server. Every request goes through the
//! `github` switch of [`crate::net`], to `github.com` and `api.github.com`
//! only.

use crate::error::{localized, Code};
use crate::net::{self, FeatureId, Net};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::Url;
use tokio::sync::Notify;

/// The `lockpick-desktop` App's client id, from the build's environment.
const CLIENT_ID: Option<&str> = option_env!("LOCKPICK_GITHUB_CLIENT_ID");
/// The App's name on github.com, for its install page.
const APP_SLUG: &str = match option_env!("LOCKPICK_GITHUB_APP_SLUG") {
    Some(s) => s,
    None => "lockpick-desktop",
};

/// Where the user types the code. GitHub's answer must name this page.
pub const DEVICE_PAGE: &str = "https://github.com/login/device";
const DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
pub const API: &str = "https://api.github.com";
/// Where the user revokes the App's access to their account.
pub const AUTHORIZATIONS_PAGE: &str = "https://github.com/settings/apps/authorizations";

const SERVICE: &str = "com.getlockpick.desktop";
const ACCOUNT: &str = "github-token";
/// Any answer from GitHub larger than this is refused.
const MAX_JSON: u64 = 4 << 20;
/// The list stops here: more than this is not a list anyone reads.
pub const MAX_REPOS: usize = 2000;
const PER_PAGE: usize = 100;

pub fn client_id() -> Option<&'static str> {
    CLIENT_ID.map(str::trim).filter(|c| valid_client_id(c))
}

/// GitHub App client ids are letters, digits and dots (`Iv23li…`).
fn valid_client_id(s: &str) -> bool {
    (8..=64).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.')
}

fn valid_slug(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// The page where the user picks which repositories the App may read.
pub fn install_page() -> String {
    let slug = if valid_slug(APP_SLUG) {
        APP_SLUG
    } else {
        "lockpick-desktop"
    };
    format!("https://github.com/apps/{slug}/installations/new")
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// What the keychain holds. Its `Debug` never prints a token.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Token {
    pub access: String,
    #[serde(default)]
    pub refresh: Option<String>,
    /// Unix seconds; `None` for a token that does not expire.
    #[serde(default)]
    pub expires_at: Option<u64>,
    #[serde(default)]
    pub refresh_expires_at: Option<u64>,
    pub login: String,
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Token")
            .field("login", &self.login)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

impl Token {
    /// Usable for one more minute at least.
    fn fresh(&self, at: u64) -> bool {
        self.expires_at.is_none_or(|e| e > at + 60)
    }

    fn can_refresh(&self, at: u64) -> bool {
        self.refresh.is_some() && self.refresh_expires_at.is_none_or(|e| e > at + 60)
    }
}

/// Where the token is kept: the system keychain, or memory in tests.
pub trait Secrets: Send + Sync {
    fn get(&self) -> Result<Option<String>>;
    fn set(&self, value: &str) -> Result<()>;
    fn delete(&self) -> Result<()>;
}

fn no_keychain(e: impl fmt::Display) -> anyhow::Error {
    localized(
        Code::Keychain,
        format!("This computer has no keychain Lockpick can use ({e}), and the GitHub token is never written to a file. Set up the system keychain and connect again."),
        format!("Este computador não tem um chaveiro que o Lockpick possa usar ({e}), e o token do GitHub nunca é gravado em arquivo. Configure o chaveiro do sistema e conecte de novo."),
    )
}

/// The operating system's keychain. No file fallback, unlike the backup
/// key: a token that can write to the user's repositories stays off disk.
pub struct Keychain;

impl Keychain {
    fn entry() -> Result<keyring::Entry> {
        keyring::Entry::new(SERVICE, ACCOUNT).map_err(no_keychain)
    }
}

impl Secrets for Keychain {
    fn get(&self) -> Result<Option<String>> {
        match Self::entry()?.get_password() {
            Ok(s) => Ok(Some(s)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(no_keychain(e)),
        }
    }

    fn set(&self, value: &str) -> Result<()> {
        let entry = Self::entry()?;
        entry.set_password(value).map_err(no_keychain)?;
        // Read it back: some stores accept a write and drop it.
        match entry.get_password() {
            Ok(s) if s == value => Ok(()),
            _ => Err(no_keychain("it did not keep the token")),
        }
    }

    fn delete(&self) -> Result<()> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(no_keychain(e)),
        }
    }
}

/// A keychain in memory: tests, and debug runs with their own data
/// folder, which never touch the user's keychain.
#[derive(Default)]
pub struct Memory(pub Mutex<Option<String>>);

impl Secrets for Memory {
    fn get(&self) -> Result<Option<String>> {
        Ok(lock(&self.0).clone())
    }
    fn set(&self, value: &str) -> Result<()> {
        *lock(&self.0) = Some(value.to_string());
        Ok(())
    }
    fn delete(&self) -> Result<()> {
        *lock(&self.0) = None;
        Ok(())
    }
}

/// A device flow the user is going through: GitHub's device code (it stays
/// here, the page only sees the user code) and how often to ask.
struct Pending {
    device_code: String,
    interval: u64,
    expires_at: u64,
}

/// What the page knows about the connection.
#[derive(Debug, Serialize)]
pub struct GithubStatus {
    /// False in a build without a client id: GitHub is not available.
    pub configured: bool,
    /// The connected account, if any.
    pub login: Option<String>,
    /// The `github` switch of Privacy and network.
    pub enabled: bool,
    pub hosts: &'static [&'static str],
}

/// The code to type at [`DEVICE_PAGE`].
#[derive(Debug, Serialize)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: &'static str,
    pub expires_in: u64,
}

/// One repository of the list.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Repo {
    /// `owner/name`, checked.
    pub full_name: String,
    pub private: bool,
    pub archived: bool,
    pub default_branch: String,
    /// ISO 8601, as GitHub gives it.
    pub pushed_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RepoList {
    pub repos: Vec<Repo>,
    /// The list stopped at [`MAX_REPOS`].
    pub truncated: bool,
    /// Where to give the App more repositories.
    pub install_url: String,
}

pub struct Github {
    secrets: Box<dyn Secrets>,
    pending: Mutex<Option<Pending>>,
    cancel: Notify,
    /// The token read from the keychain in this session.
    cached: Mutex<Option<Token>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn not_configured() -> anyhow::Error {
    localized(
        Code::Other,
        "This build of Lockpick was made without the GitHub App's id, so it cannot connect to GitHub.",
        "Esta versão do Lockpick foi feita sem o id do App do GitHub, então não conecta ao GitHub.",
    )
}

fn unreachable(detail: impl fmt::Display) -> anyhow::Error {
    localized(
        Code::Offline,
        format!("GitHub did not answer ({detail}). Check the connection and try again."),
        format!("O GitHub não respondeu ({detail}). Confira a conexão e tente de novo."),
    )
}

fn auth_lost() -> anyhow::Error {
    localized(
        Code::GithubAuth,
        "GitHub no longer accepts this connection (it expired or was revoked). Connect again.",
        "O GitHub não aceita mais esta conexão (expirou ou foi revogada). Conecte de novo.",
    )
}

fn not_connected() -> anyhow::Error {
    localized(
        Code::GithubAuth,
        "GitHub is not connected.",
        "O GitHub não está conectado.",
    )
}

/// Reads a body of at most `max` bytes.
async fn read_capped(mut resp: reqwest::Response, max: u64) -> Result<Vec<u8>> {
    if resp.content_length().is_some_and(|n| n > max) {
        return Err(unreachable("the answer is too large"));
    }
    let mut out = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(unreachable)? {
        if (out.len() + chunk.len()) as u64 > max {
            return Err(unreachable("the answer is too large"));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// The same TLS stack as the updater and "Update base" (rustls with ring).
fn ensure_tls() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

/// The client for every GitHub request: HTTPS, redirects only to GitHub's
/// hosts, no version or anything else about this install.
pub fn client() -> Result<reqwest::Client> {
    ensure_tls();
    Ok(
        net::configure(FeatureId::Github)(reqwest::Client::builder())
            .user_agent("lockpick-desktop")
            .connect_timeout(Duration::from_secs(30))
            .timeout(Duration::from_secs(120))
            .build()?,
    )
}

/// Downloads of a whole repository take longer than an API call.
fn client_for_downloads() -> Result<reqwest::Client> {
    ensure_tls();
    Ok(
        net::configure(FeatureId::Github)(reqwest::Client::builder())
            .user_agent("lockpick-desktop")
            .connect_timeout(Duration::from_secs(30))
            .timeout(Duration::from_secs(600))
            .build()?,
    )
}

fn too_large(max: u64) -> anyhow::Error {
    localized(
        Code::Other,
        format!("The repository is larger than {} MB to download; scan it from a folder on this computer instead.", max >> 20),
        format!("O repositório passa de {} MB para baixar; varra a partir de uma pasta deste computador.", max >> 20),
    )
}

fn checked(url: &str) -> Result<Url> {
    let u: Url = url.parse()?;
    if !net::allowed(FeatureId::Github, &u) {
        return Err(anyhow!("{url} is outside GitHub's hosts"));
    }
    Ok(u)
}

/// A form POST to github.com that answers JSON.
async fn post_form(
    client: &reqwest::Client,
    url: &str,
    form: &[(&str, &str)],
) -> Result<serde_json::Value> {
    let body: String = form
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect::<Vec<_>>()
        .join("&");
    let resp = client
        .post(checked(url)?)
        .header("Accept", "application/json")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await
        .map_err(unreachable)?;
    let status = resp.status();
    let bytes = read_capped(resp, MAX_JSON).await?;
    if status.is_server_error() {
        return Err(unreachable(format!("HTTP {}", status.as_u16())));
    }
    serde_json::from_slice(&bytes).map_err(|_| unreachable(format!("HTTP {}", status.as_u16())))
}

/// `application/x-www-form-urlencoded` for the few values sent.
fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A GET on the API with the user's token. 401 means the token is gone.
pub async fn api_get(
    client: &reqwest::Client,
    token: &str,
    url: &str,
) -> Result<serde_json::Value> {
    api_get_as(client, Some(token), url, false).await
}

/// No such repository, or a private one GitHub will not show without a
/// connection (it answers 404 for both).
fn repo_not_found(connected: bool) -> anyhow::Error {
    if connected {
        localized(
            Code::NotFound,
            "GitHub has no repository by that name that Lockpick may read. Check the name, or choose it in the GitHub App's settings.",
            "O GitHub não tem um repositório com esse nome que o Lockpick possa ler. Confira o nome ou escolha-o nas configurações do App do GitHub.",
        )
    } else {
        localized(
            Code::NotFound,
            "GitHub has no public repository by that name. If it is private, connect GitHub first.",
            "O GitHub não tem um repositório público com esse nome. Se ele for privado, conecte o GitHub antes.",
        )
    }
}

/// GitHub's hourly limit, which is low without a connection.
fn rate_limited(connected: bool) -> anyhow::Error {
    if connected {
        localized(
            Code::Offline,
            "GitHub's hourly request limit was reached. Try again in a few minutes.",
            "O limite de pedidos por hora do GitHub acabou. Tente de novo em alguns minutos.",
        )
    } else {
        localized(
            Code::Offline,
            "GitHub's hourly limit for use without a connection was reached. Connect GitHub, or try again within the hour.",
            "O limite por hora do GitHub para uso sem conexão acabou. Conecte o GitHub ou tente de novo dentro de uma hora.",
        )
    }
}

/// What a failed answer means. `repo`: a call about one repository (DK5),
/// where 404 and the rate limit have their own message.
fn status_error(resp: &reqwest::Response, connected: bool, repo: bool) -> anyhow::Error {
    let status = resp.status().as_u16();
    if !repo {
        return if status == 401 {
            auth_lost()
        } else {
            unreachable(format!("HTTP {status}"))
        };
    }
    let out_of_calls = resp
        .headers()
        .get("x-ratelimit-remaining")
        .is_some_and(|v| v.as_bytes() == b"0");
    match status {
        401 => auth_lost(),
        404 => repo_not_found(connected),
        429 => rate_limited(connected),
        403 if out_of_calls => rate_limited(connected),
        _ => unreachable(format!("HTTP {status}")),
    }
}

/// A GET on the API, with the token when there is one: public repositories
/// can be read without (DK5).
async fn api_get_as(
    client: &reqwest::Client,
    token: Option<&str>,
    url: &str,
    repo: bool,
) -> Result<serde_json::Value> {
    let mut req = client
        .get(checked(url)?)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(t) = token {
        req = req.bearer_auth(t);
    }
    let resp = req.send().await.map_err(unreachable)?;
    let status = resp.status();
    if !status.is_success() {
        return Err(status_error(&resp, token.is_some(), repo));
    }
    let bytes = read_capped(resp, MAX_JSON).await?;
    serde_json::from_slice(&bytes).map_err(|_| unreachable("an answer that is not JSON"))
}

/// The answer to `login/device/code`.
fn parse_device(v: &serde_json::Value, at: u64) -> Result<(Pending, DeviceCode)> {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str());
    let n = |k: &str| v.get(k).and_then(|x| x.as_u64());
    if let Some(e) = s("error") {
        return Err(localized(
            Code::Other,
            format!("GitHub refused to start the connection ({e})."),
            format!("O GitHub recusou começar a conexão ({e})."),
        ));
    }
    let (Some(device_code), Some(user_code)) = (s("device_code"), s("user_code")) else {
        return Err(unreachable("an answer without a code"));
    };
    // The page shows the user code: GitHub's are like `WDJB-MJHT`.
    let user_code_ok = (4..=16).contains(&user_code.len())
        && user_code
            .bytes()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'-');
    // The user is only ever sent to github.com's own device page.
    if !user_code_ok || s("verification_uri") != Some(DEVICE_PAGE) || device_code.len() > 256 {
        return Err(unreachable("an answer that does not look like GitHub's"));
    }
    let expires_in = n("expires_in").unwrap_or(900).clamp(60, 1800);
    let interval = n("interval").unwrap_or(5).clamp(5, 60);
    Ok((
        Pending {
            device_code: device_code.to_string(),
            interval,
            expires_at: at + expires_in,
        },
        DeviceCode {
            user_code: user_code.to_string(),
            verification_uri: DEVICE_PAGE,
            expires_in,
        },
    ))
}

/// One answer of `login/oauth/access_token` while waiting.
#[derive(Debug, PartialEq, Eq)]
enum Poll {
    Token(Token),
    Pending,
    /// Ask less often: GitHub's new interval.
    SlowDown(u64),
    Denied,
    Expired,
    Failed(String),
}

fn parse_token(v: &serde_json::Value, at: u64, login: &str) -> Poll {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str());
    let n = |k: &str| v.get(k).and_then(|x| x.as_u64());
    match s("error") {
        Some("authorization_pending") => return Poll::Pending,
        Some("slow_down") => return Poll::SlowDown(n("interval").unwrap_or(10).clamp(5, 120)),
        Some("access_denied") => return Poll::Denied,
        Some("expired_token") => return Poll::Expired,
        Some(e) => return Poll::Failed(e.chars().take(64).collect()),
        None => {}
    }
    match s("access_token") {
        Some(t) if !t.is_empty() && t.len() <= 1024 => Poll::Token(Token {
            access: t.to_string(),
            refresh: s("refresh_token")
                .filter(|r| !r.is_empty() && r.len() <= 1024)
                .map(str::to_string),
            expires_at: n("expires_in").map(|e| at + e),
            refresh_expires_at: n("refresh_token_expires_in").map(|e| at + e),
            login: login.to_string(),
        }),
        _ => Poll::Failed("no token".into()),
    }
}

/// `owner/name` with GitHub's characters only: it ends up in URLs and paths.
pub fn valid_full_name(s: &str) -> bool {
    let ok = |p: &str| {
        (1..=100).contains(&p.len())
            && p != "."
            && p != ".."
            && p.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
    };
    matches!(s.split_once('/'), Some((o, n)) if ok(o) && ok(n))
}

fn parse_repos(v: &serde_json::Value) -> Vec<Repo> {
    let Some(list) = v.get("repositories").and_then(|r| r.as_array()) else {
        return vec![];
    };
    list.iter()
        .filter_map(|r| {
            let full_name = r.get("full_name")?.as_str()?;
            let default_branch = r.get("default_branch")?.as_str()?;
            if !valid_full_name(full_name)
                || default_branch.is_empty()
                || default_branch.len() > 255
            {
                return None;
            }
            Some(Repo {
                full_name: full_name.to_string(),
                private: r.get("private").and_then(|x| x.as_bool()).unwrap_or(true),
                archived: r.get("archived").and_then(|x| x.as_bool()).unwrap_or(false),
                default_branch: default_branch.to_string(),
                pushed_at: r
                    .get("pushed_at")
                    .and_then(|x| x.as_str())
                    .filter(|p| p.len() <= 40)
                    .map(str::to_string),
            })
        })
        .collect()
}

impl Github {
    pub fn new(secrets: Box<dyn Secrets>) -> Self {
        Github {
            secrets,
            pending: Mutex::new(None),
            cancel: Notify::new(),
            cached: Mutex::new(None),
        }
    }

    /// The saved token, from memory or the keychain. A damaged entry is
    /// dropped: the user connects again.
    fn token(&self) -> Result<Option<Token>> {
        if let Some(t) = lock(&self.cached).clone() {
            return Ok(Some(t));
        }
        let Some(raw) = self.secrets.get()? else {
            return Ok(None);
        };
        match serde_json::from_str::<Token>(&raw) {
            Ok(t) => {
                *lock(&self.cached) = Some(t.clone());
                Ok(Some(t))
            }
            Err(_) => {
                self.secrets.delete()?;
                Ok(None)
            }
        }
    }

    fn save(&self, t: &Token) -> Result<()> {
        self.secrets.set(&serde_json::to_string(t)?)?;
        *lock(&self.cached) = Some(t.clone());
        Ok(())
    }

    fn forget(&self) -> Result<()> {
        *lock(&self.cached) = None;
        self.secrets.delete()
    }

    pub fn status(&self, net: &Net) -> GithubStatus {
        GithubStatus {
            configured: client_id().is_some(),
            // A keychain that cannot be read is "not connected" here; the
            // error shows when the user acts.
            login: self.token().ok().flatten().map(|t| t.login),
            enabled: net.enabled(FeatureId::Github),
            hosts: FeatureId::Github.hosts(),
        }
    }

    /// Starts the device flow. Asking to connect is the user turning the
    /// `github` switch on.
    pub async fn start(&self, net: &Net) -> Result<DeviceCode> {
        let id = client_id().ok_or_else(not_configured)?;
        net.set(FeatureId::Github, true)?;
        let v = net
            .run(FeatureId::Github, async {
                post_form(&client()?, DEVICE_CODE_URL, &[("client_id", id)]).await
            })
            .await?;
        let (pending, code) = parse_device(&v, now())?;
        *lock(&self.pending) = Some(pending);
        Ok(code)
    }

    /// Waits until the user enters the code on GitHub (or refuses, or the
    /// code expires, or [`Github::cancel`]), then keeps the token.
    pub async fn wait(&self, net: &Net) -> Result<GithubStatus> {
        let id = client_id().ok_or_else(not_configured)?;
        let (device_code, mut interval, expires_at) = {
            let p = lock(&self.pending);
            let p = p
                .as_ref()
                .ok_or_else(|| anyhow!("no connection in progress"))?;
            (p.device_code.clone(), p.interval, p.expires_at)
        };
        let cancelled = self.cancel.notified();
        tokio::pin!(cancelled);
        cancelled.as_mut().enable();
        let client = client()?;
        let token = loop {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(interval)) => {}
                _ = &mut cancelled => {
                    *lock(&self.pending) = None;
                    return Err(crate::error::cancelled_connect());
                }
            }
            if now() >= expires_at {
                *lock(&self.pending) = None;
                return Err(expired());
            }
            let v = net
                .run(FeatureId::Github, async {
                    post_form(
                        &client,
                        TOKEN_URL,
                        &[
                            ("client_id", id),
                            ("device_code", &device_code),
                            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                        ],
                    )
                    .await
                })
                .await?;
            match parse_token(&v, now(), "") {
                Poll::Pending => {}
                Poll::SlowDown(n) => interval = n.max(interval + 5),
                Poll::Token(t) => break t,
                Poll::Denied => {
                    *lock(&self.pending) = None;
                    return Err(localized(
                        Code::GithubAuth,
                        "The connection was refused on GitHub.",
                        "A conexão foi recusada no GitHub.",
                    ));
                }
                Poll::Expired => {
                    *lock(&self.pending) = None;
                    return Err(expired());
                }
                Poll::Failed(e) => {
                    *lock(&self.pending) = None;
                    return Err(localized(
                        Code::GithubAuth,
                        format!("GitHub did not connect ({e})."),
                        format!("O GitHub não conectou ({e})."),
                    ));
                }
            }
        };
        *lock(&self.pending) = None;
        let user = net
            .run(
                FeatureId::Github,
                api_get(&client, &token.access, &format!("{API}/user")),
            )
            .await?;
        let login = user
            .get("login")
            .and_then(|l| l.as_str())
            .filter(|l| valid_full_name(&format!("{l}/x")))
            .ok_or_else(|| unreachable("an account without a name"))?;
        self.save(&Token {
            login: login.to_string(),
            ..token
        })?;
        Ok(self.status(net))
    }

    pub fn cancel(&self) {
        self.cancel.notify_waiters();
    }

    /// Forgets the token on this computer and turns the switch off. The
    /// App's access is revoked on GitHub's own page ([`AUTHORIZATIONS_PAGE`]):
    /// revoking from here would need the client secret.
    pub fn disconnect(&self, net: &Net) -> Result<GithubStatus> {
        self.cancel();
        self.forget()?;
        net.set(FeatureId::Github, false)?;
        Ok(self.status(net))
    }

    /// A token to use now, refreshed first when it is about to expire. A
    /// token GitHub no longer takes is forgotten.
    pub async fn access(&self, net: &Net) -> Result<String> {
        let t = self.token()?.ok_or_else(not_connected)?;
        let at = now();
        if t.fresh(at) {
            return Ok(t.access);
        }
        let id = client_id().ok_or_else(not_configured)?;
        if !t.can_refresh(at) {
            self.forget()?;
            return Err(auth_lost());
        }
        let refresh = t.refresh.clone().unwrap_or_default();
        let v = net
            .run(FeatureId::Github, async {
                post_form(
                    &client()?,
                    TOKEN_URL,
                    &[
                        ("client_id", id),
                        ("grant_type", "refresh_token"),
                        ("refresh_token", &refresh),
                    ],
                )
                .await
            })
            .await?;
        match parse_token(&v, now(), &t.login) {
            Poll::Token(new) => {
                self.save(&new)?;
                Ok(new.access)
            }
            _ => {
                self.forget()?;
                Err(auth_lost())
            }
        }
    }

    /// A call with the token: a 401 forgets it.
    pub async fn get(&self, net: &Net, url: &str) -> Result<serde_json::Value> {
        let token = self.access(net).await?;
        let r = net
            .run(FeatureId::Github, async {
                api_get(&client()?, &token, url).await
            })
            .await;
        if let Err(e) = &r {
            if e.downcast_ref::<crate::error::Localized>()
                .is_some_and(|l| l.code == Code::GithubAuth)
            {
                self.forget()?;
            }
        }
        r
    }

    /// The token when GitHub is connected, none when it is not: public
    /// repositories are read without one (DK5), at GitHub's lower limit.
    async fn maybe_access(&self, net: &Net) -> Result<Option<String>> {
        if self.token()?.is_none() {
            return Ok(None);
        }
        self.access(net).await.map(Some)
    }

    /// Forgets a token GitHub no longer takes.
    fn forget_on_auth_error<T>(&self, r: &Result<T>) -> Result<()> {
        if let Err(e) = r {
            if e.downcast_ref::<crate::error::Localized>()
                .is_some_and(|l| l.code == Code::GithubAuth)
            {
                self.forget()?;
            }
        }
        Ok(())
    }

    /// A call about one repository (DK5): with the token when connected,
    /// without when not (public repositories only).
    pub async fn get_repo(&self, net: &Net, url: &str) -> Result<serde_json::Value> {
        let token = self.maybe_access(net).await?;
        let r = net
            .run(FeatureId::Github, async {
                api_get_as(&client()?, token.as_deref(), url, true).await
            })
            .await;
        self.forget_on_auth_error(&r)?;
        r
    }

    /// Downloads `url` (an API URL that redirects to `codeload.github.com`)
    /// into the new file `to`, at most `max` bytes, with the token when
    /// connected. The token is sent to the API only: the HTTP client drops
    /// it on a redirect to another host, and GitHub's redirect carries its
    /// own short-lived access.
    pub async fn download(
        &self,
        net: &Net,
        url: &str,
        to: &std::path::Path,
        max: u64,
    ) -> Result<u64> {
        let token = self.maybe_access(net).await?;
        let url = checked(url)?;
        let to = to.to_path_buf();
        let r = net
            .run(FeatureId::Github, async move {
                let mut req = client_for_downloads()?
                    .get(url)
                    .header("Accept", "application/vnd.github+json")
                    .header("X-GitHub-Api-Version", "2022-11-28");
                if let Some(t) = &token {
                    req = req.bearer_auth(t);
                }
                let mut resp = req.send().await.map_err(unreachable)?;
                if !resp.status().is_success() {
                    return Err(status_error(&resp, token.is_some(), true));
                }
                if resp.content_length().is_some_and(|n| n > max) {
                    return Err(too_large(max));
                }
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&to)?;
                let mut n = 0u64;
                while let Some(chunk) = resp.chunk().await.map_err(unreachable)? {
                    n += chunk.len() as u64;
                    if n > max {
                        return Err(too_large(max));
                    }
                    std::io::Write::write_all(&mut f, &chunk)?;
                }
                Ok(n)
            })
            .await;
        self.forget_on_auth_error(&r)?;
        r
    }

    /// A write to the API (DK6) with the token: the status and the answer,
    /// for the caller to tell "already exists" from a refusal. A 401
    /// forgets the token.
    pub async fn send(
        &self,
        net: &Net,
        method: reqwest::Method,
        url: &str,
        body: &serde_json::Value,
    ) -> Result<(u16, serde_json::Value)> {
        let token = self.access(net).await?;
        let url = checked(url)?;
        let body = serde_json::to_vec(body)?;
        let r = net
            .run(FeatureId::Github, async move {
                let resp = client()?
                    .request(method, url)
                    .bearer_auth(&token)
                    .header("Accept", "application/vnd.github+json")
                    .header("X-GitHub-Api-Version", "2022-11-28")
                    .header("Content-Type", "application/json")
                    .body(body)
                    .send()
                    .await
                    .map_err(unreachable)?;
                let status = resp.status().as_u16();
                if status == 401 {
                    return Err(auth_lost());
                }
                let bytes = read_capped(resp, MAX_JSON).await?;
                let v = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
                Ok((status, v))
            })
            .await;
        if let Err(e) = &r {
            if e.downcast_ref::<crate::error::Localized>()
                .is_some_and(|l| l.code == Code::GithubAuth)
            {
                self.forget()?;
            }
        }
        r
    }

    /// The repositories the user gave the App, in every installation.
    pub async fn repos(&self, net: &Net) -> Result<RepoList> {
        let mut repos = Vec::new();
        let mut truncated = false;
        let installs = self
            .get(
                net,
                &format!("{API}/user/installations?per_page={PER_PAGE}"),
            )
            .await?;
        let ids: Vec<u64> = installs
            .get("installations")
            .and_then(|i| i.as_array())
            .map(|l| l.iter().filter_map(|i| i.get("id")?.as_u64()).collect())
            .unwrap_or_default();
        'all: for id in ids {
            for page in 1.. {
                let v = self
                    .get(
                        net,
                        &format!("{API}/user/installations/{id}/repositories?per_page={PER_PAGE}&page={page}"),
                    )
                    .await?;
                let got = v
                    .get("repositories")
                    .and_then(|r| r.as_array())
                    .map_or(0, Vec::len);
                repos.extend(parse_repos(&v));
                if repos.len() >= MAX_REPOS {
                    repos.truncate(MAX_REPOS);
                    truncated = true;
                    break 'all;
                }
                if got < PER_PAGE {
                    break;
                }
            }
        }
        repos.sort_by(|a, b| {
            b.pushed_at
                .cmp(&a.pushed_at)
                .then(a.full_name.cmp(&b.full_name))
        });
        repos.dedup_by(|a, b| a.full_name == b.full_name);
        Ok(RepoList {
            repos,
            truncated,
            install_url: install_page(),
        })
    }
}

fn expired() -> anyhow::Error {
    localized(
        Code::GithubAuth,
        "The code expired before it was entered on GitHub. Start again.",
        "O código expirou antes de ser digitado no GitHub. Comece de novo.",
    )
}

/// A pull request's page (DK6), from a checked name and a number.
pub fn pull_page(repo: &str, number: u64) -> Result<String> {
    if !valid_full_name(repo) || number == 0 {
        return Err(anyhow!("not a pull request"));
    }
    Ok(format!("https://github.com/{repo}/pull/{number}"))
}

/// The pages the app may open for GitHub, by name; `pull` with the
/// repository and the number.
pub fn page(which: &str, repo: Option<&str>, number: Option<u64>) -> Result<String> {
    Ok(match which {
        "device" => DEVICE_PAGE.to_string(),
        "install" => install_page(),
        "authorizations" => AUTHORIZATIONS_PAGE.to_string(),
        "pull" => pull_page(repo.unwrap_or(""), number.unwrap_or(0))?,
        _ => return Err(anyhow!("unknown page")),
    })
}

/// For the app's state: one GitHub connection per process.
pub type Shared = Arc<Github>;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn client_ids_and_slugs() {
        assert!(valid_client_id("Iv23liABCDEF12345678"));
        assert!(valid_client_id("Iv1.0123456789abcdef"));
        assert!(!valid_client_id("Iv1"));
        assert!(!valid_client_id("Iv23li ABCDEF"));
        assert!(!valid_client_id("Iv23li&x=1secret"));
        assert!(valid_slug("lockpick-desktop"));
        assert!(!valid_slug("Lockpick"));
        assert!(!valid_slug("a/b"));
        assert!(install_page().starts_with("https://github.com/apps/"));
    }

    #[test]
    fn device_answer_is_checked() {
        let ok = json!({"device_code": "3584d83530557fdd1f46af8289938c8ef79f9dc5", "user_code": "WDJB-MJHT",
            "verification_uri": "https://github.com/login/device", "expires_in": 900, "interval": 5});
        let (p, c) = parse_device(&ok, 1000).unwrap();
        assert_eq!(c.user_code, "WDJB-MJHT");
        assert_eq!(c.verification_uri, DEVICE_PAGE);
        assert_eq!((p.interval, p.expires_at), (5, 1900));
        // The user is never sent anywhere but github.com's own page.
        let mut evil = ok.clone();
        evil["verification_uri"] = json!("https://github.com.evil.example/login/device");
        assert!(parse_device(&evil, 0).is_err());
        let mut odd = ok.clone();
        odd["user_code"] = json!("<b>hi</b>");
        assert!(parse_device(&odd, 0).is_err());
        // An interval of 0 would hammer GitHub.
        let mut fast = ok;
        fast["interval"] = json!(0);
        assert_eq!(parse_device(&fast, 0).unwrap().0.interval, 5);
        assert!(parse_device(&json!({"error": "device_flow_disabled"}), 0).is_err());
    }

    #[test]
    fn token_answers() {
        let p = |v| parse_token(&v, 100, "ana");
        assert_eq!(p(json!({"error": "authorization_pending"})), Poll::Pending);
        assert_eq!(
            p(json!({"error": "slow_down", "interval": 10})),
            Poll::SlowDown(10)
        );
        assert_eq!(p(json!({"error": "access_denied"})), Poll::Denied);
        assert_eq!(p(json!({"error": "expired_token"})), Poll::Expired);
        assert!(matches!(
            p(json!({"error": "incorrect_device_code"})),
            Poll::Failed(_)
        ));
        assert!(matches!(
            p(json!({"token_type": "bearer"})),
            Poll::Failed(_)
        ));
        let Poll::Token(t) = p(
            json!({"access_token": "ghu_x", "expires_in": 28800, "refresh_token": "ghr_y",
            "refresh_token_expires_in": 15897600, "token_type": "bearer", "scope": ""}),
        ) else {
            panic!("token");
        };
        assert_eq!(t.access, "ghu_x");
        assert_eq!(t.refresh.as_deref(), Some("ghr_y"));
        assert_eq!(t.expires_at, Some(28900));
        assert!(t.fresh(100) && !t.fresh(28850) && t.can_refresh(28850));
        // A token without expiry is always fresh.
        let Poll::Token(t) = p(json!({"access_token": "ghu_x"})) else {
            panic!("token");
        };
        assert!(t.fresh(u64::MAX - 100) && !t.can_refresh(0));
        // Debug never shows a token.
        assert!(!format!("{t:?}").contains("ghu_x"));
    }

    #[test]
    fn repository_names() {
        assert!(valid_full_name("ana/meu-saas"));
        assert!(valid_full_name("agencia/cliente.x_2"));
        for bad in [
            "ana", "ana/", "/x", "ana/../x", "ana/..", "a/b/c", "ana/x y", "ana/x%2f", "ana/x?y",
        ] {
            assert!(!valid_full_name(bad), "{bad}");
        }
        let v = json!({"total_count": 3, "repositories": [
            {"full_name": "ana/meu-saas", "private": true, "default_branch": "main", "pushed_at": "2026-12-01T10:00:00Z"},
            {"full_name": "ana/../etc", "private": true, "default_branch": "main"},
            {"full_name": "ana/landing", "private": false, "archived": true, "default_branch": "master"}
        ]});
        let r = parse_repos(&v);
        assert_eq!(r.len(), 2);
        assert!(r[1].archived && !r[1].private);
    }

    #[test]
    fn the_token_lives_in_the_keychain_only() {
        let dir = tempfile::tempdir().unwrap();
        let net = Net::new(Arc::new(crate::store::Store::new(dir.path().to_path_buf())));
        let mem = Arc::new(Memory::default());
        struct Shared(Arc<Memory>);
        impl Secrets for Shared {
            fn get(&self) -> Result<Option<String>> {
                self.0.get()
            }
            fn set(&self, v: &str) -> Result<()> {
                self.0.set(v)
            }
            fn delete(&self) -> Result<()> {
                self.0.delete()
            }
        }
        let gh = Github::new(Box::new(Shared(mem.clone())));
        assert_eq!(gh.status(&net).login, None);
        gh.save(&Token {
            access: "ghu_secret".into(),
            refresh: None,
            expires_at: None,
            refresh_expires_at: None,
            login: "ana".into(),
        })
        .unwrap();
        assert_eq!(gh.status(&net).login.as_deref(), Some("ana"));
        // Nothing of it in the app's data folder.
        for e in walk(dir.path()) {
            let bytes = std::fs::read(&e).unwrap();
            assert!(
                !String::from_utf8_lossy(&bytes).contains("ghu_secret"),
                "{}",
                e.display()
            );
        }
        // A damaged entry is dropped, not used.
        *lock(&mem.0) = Some("not json".into());
        *lock(&gh.cached) = None;
        assert_eq!(gh.status(&net).login, None);
        assert!(lock(&mem.0).is_none());
        // Disconnecting forgets it and turns the switch off.
        gh.save(&Token {
            access: "ghu_secret".into(),
            refresh: None,
            expires_at: None,
            refresh_expires_at: None,
            login: "ana".into(),
        })
        .unwrap();
        net.set(FeatureId::Github, true).unwrap();
        let s = gh.disconnect(&net).unwrap();
        assert!(s.login.is_none() && !s.enabled);
        assert!(lock(&mem.0).is_none());
    }

    fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut out = vec![];
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else {
                out.push(p);
            }
        }
        out
    }

    #[test]
    fn pages_by_name_only() {
        assert_eq!(page("device", None, None).unwrap(), DEVICE_PAGE);
        assert!(page("install", None, None)
            .unwrap()
            .starts_with("https://github.com/apps/"));
        assert!(page("https://evil.example", None, None).is_err());
        assert_eq!(
            page("pull", Some("ana/app"), Some(7)).unwrap(),
            "https://github.com/ana/app/pull/7"
        );
        assert!(page("pull", Some("ana/../x"), Some(7)).is_err());
        assert!(page("pull", None, Some(7)).is_err());
    }

    #[test]
    fn form_values_are_encoded() {
        assert_eq!(enc("urn:ietf:params"), "urn%3Aietf%3Aparams");
        assert_eq!(enc("a&b=c"), "a%26b%3Dc");
    }

    /// The device flow's first step against github.com with the registered
    /// App: `LOCKPICK_GITHUB_CLIENT_ID=<id> cargo test -- --ignored
    /// device_flow_starts`. It asks for a code and cancels; nobody types it.
    #[test]
    #[ignore = "talks to github.com"]
    fn device_flow_starts_on_github() {
        assert!(
            client_id().is_some(),
            "build with LOCKPICK_GITHUB_CLIENT_ID"
        );
        let data = tempfile::tempdir().unwrap();
        let store = std::sync::Arc::new(crate::store::Store::new(data.path().to_path_buf()));
        let net = Net::new(store);
        let gh = Github::new(Box::new(Memory::default()));
        let code = tauri::async_runtime::block_on(gh.start(&net)).expect("device code");
        assert_eq!(code.verification_uri, DEVICE_PAGE);
        assert_eq!(code.user_code.len(), 9, "{}", code.user_code);
        assert!(code.expires_in > 0);
        gh.cancel();
        assert!(gh.status(&net).login.is_none());
    }
}
