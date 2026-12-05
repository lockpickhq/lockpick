// SPDX-License-Identifier: AGPL-3.0-only
//! Signs release files with the Lockpick minisign key (D23, C9), the same
//! key in both formats the readers expect:
//!
//!   sign <file> <trusted comment>   writes <file>.minisig
//!   verify <file> <public key>      checks <file>.minisig, prints its
//!                                   trusted comment
//!   keygen <dir>                    a throwaway key pair for dry runs and
//!                                   test fixtures
//!
//! The secret key comes only from the environment, as the Tauri tooling
//! stores it: `TAURI_SIGNING_PRIVATE_KEY` (base64 of the minisign secret key
//! file) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Nothing here prints or
//! writes the secret key, except `keygen`'s throwaway one. Public keys are
//! in the Tauri format too: base64 of the minisign public key file.

use minisign::{PublicKeyBox, SecretKeyBox, SignatureBox};
use std::io::Cursor;
use std::process::ExitCode;

type Result<T> = std::result::Result<T, String>;

fn b64(s: &str) -> Result<String> {
    // The minisign crate has no plain base64 decoder for whole files; a tiny
    // one keeps this tool to one dependency.
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.trim().bytes().filter(|c| !c.is_ascii_whitespace()) {
        if c == b'=' {
            break;
        }
        let v = T.iter().position(|&t| t == c).ok_or("not base64")? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    String::from_utf8(out).map_err(|_| "not text".into())
}

fn encode(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |a, (i, &b)| a | (u32::from(b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

fn env(name: &str) -> Result<String> {
    std::env::var(name).map_err(|_| format!("{name} is not set"))
}

fn sign(file: &str, trusted: &str) -> Result<()> {
    if trusted.contains('\n') {
        return Err("the trusted comment must be one line".into());
    }
    let key = env("TAURI_SIGNING_PRIVATE_KEY")?;
    let password = env("TAURI_SIGNING_PRIVATE_KEY_PASSWORD").unwrap_or_default();
    // Base64 of the key file, as Tauri keeps it; the key file itself also works.
    let text = if key.trim_start().starts_with("untrusted comment:") {
        key
    } else {
        b64(&key).map_err(|_| "TAURI_SIGNING_PRIVATE_KEY is not a minisign key")?
    };
    let sk = SecretKeyBox::from_string(&text)
        .and_then(|b| b.into_secret_key(Some(password)))
        .map_err(|_| "cannot open the secret key (wrong key or password)")?;
    let data = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let sig = minisign::sign(
        None,
        &sk,
        Cursor::new(data),
        Some(trusted),
        Some("signature from the lockpick release key"),
    )
    .map_err(|e| format!("signing {file}: {e}"))?;
    std::fs::write(format!("{file}.minisig"), sig.to_string()).map_err(|e| e.to_string())
}

fn verify(file: &str, public: &str) -> Result<()> {
    let pk = PublicKeyBox::from_string(&b64(public)?)
        .and_then(|b| b.into_public_key())
        .map_err(|_| "not a minisign public key")?;
    let sig = std::fs::read_to_string(format!("{file}.minisig")).map_err(|e| e.to_string())?;
    let sig = SignatureBox::from_string(&sig).map_err(|_| "not a minisign signature")?;
    let data = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    minisign::verify(&pk, &sig, Cursor::new(data), true, false, false)
        .map_err(|_| format!("{file} does not match its signature"))?;
    println!("{}", sig.trusted_comment().map_err(|e| e.to_string())?);
    Ok(())
}

fn keygen(dir: &str) -> Result<()> {
    let password = env("TAURI_SIGNING_PRIVATE_KEY_PASSWORD").unwrap_or_default();
    let kp =
        minisign::KeyPair::generate_encrypted_keypair(Some(password)).map_err(|e| e.to_string())?;
    let sk = kp.sk.to_box(None).map_err(|e| e.to_string())?.to_string();
    let pk = kp.pk.to_box().map_err(|e| e.to_string())?.to_string();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(format!("{dir}/secret.b64"), encode(sk.as_bytes()))
        .map_err(|e| e.to_string())?;
    std::fs::write(format!("{dir}/public.b64"), encode(pk.as_bytes())).map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = match args.as_slice() {
        ["sign", file, trusted] => sign(file, trusted),
        ["verify", file, public] => verify(file, public),
        ["keygen", dir] => keygen(dir),
        _ => Err(
            "usage: sign <file> <trusted comment> | verify <file> <public key> | keygen <dir>"
                .into(),
        ),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
