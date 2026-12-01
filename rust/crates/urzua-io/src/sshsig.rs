//! SSH signatures through `ssh-keygen -Y`: the decider's signing
//! key signs an in-session approval, and CI verifies it against the keys the
//! host lists for that login. The only place this workspace starts
//! `ssh-keygen`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::git::GitRun;

/// The namespace every approval signature is made and checked in, so a
/// signature made for git or another tool is not one here.
pub const APPROVAL_NAMESPACE: &str = "urzua-approval";

/// A presence key may wait for a touch; nothing else should take this long.
const SIGN_TIMEOUT: Duration = Duration::from_secs(60);
const VERIFY_TIMEOUT: Duration = Duration::from_secs(20);

/// The signing key git is configured with, as git itself uses it for SSH
/// signing (`gpg.format=ssh`, `user.signingkey`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SigningKey {
    /// A key file (private, or public with the private half in an agent), or
    /// a literal public key, which only an agent can sign with.
    pub source: KeySource,
    /// The public key's type (`ssh-ed25519`, `sk-ssh-ed25519@openssh.com`),
    /// when it could be read without the private key.
    pub key_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySource {
    File(PathBuf),
    Literal(String),
}

impl SigningKey {
    /// A FIDO key (`sk-` type): signing needs a touch on the device.
    pub fn is_presence_key(&self) -> bool {
        self.key_type
            .as_deref()
            .is_some_and(|t| t.starts_with("sk-"))
    }

    pub fn describe(&self) -> String {
        let what = match &self.source {
            KeySource::File(p) => format!("the key file {}", p.display()),
            KeySource::Literal(_) => "a public key held by ssh-agent".to_string(),
        };
        match &self.key_type {
            Some(t) => format!("{what} ({t})"),
            None => format!("{what} (type not readable from a public key)"),
        }
    }
}

fn git_config(root: &Path, key: &str) -> Option<String> {
    let out = GitRun::new()
        .dash_c(root)
        .args(["config", "--get", key])
        .discard_stderr()
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let v = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!v.is_empty()).then_some(v)
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

fn first_token(text: &str) -> Option<String> {
    let t = text.split_whitespace().next()?;
    (t.starts_with("ssh-") || t.starts_with("sk-") || t.starts_with("ecdsa-"))
        .then(|| t.to_string())
}

/// The signing key git is configured with in `root`, or why there is none:
/// `gpg.format` is not `ssh`, or `user.signingkey` is unset.
pub fn configured_signing_key(root: &Path) -> Result<SigningKey, String> {
    let format = git_config(root, "gpg.format");
    if format.as_deref() != Some("ssh") {
        return Err(match format {
            None => "git config gpg.format is not set to ssh".to_string(),
            Some(f) => format!("git config gpg.format is '{f}', not ssh"),
        });
    }
    let value =
        git_config(root, "user.signingkey").ok_or("git config user.signingkey is not set")?;
    let literal = value.strip_prefix("key::").unwrap_or(&value);
    if first_token(literal).is_some() {
        return Ok(SigningKey {
            key_type: first_token(literal),
            source: KeySource::Literal(literal.to_string()),
        });
    }
    let path = match value.strip_prefix("~/") {
        Some(rest) => home()
            .ok_or("user.signingkey starts with ~ and HOME is not set")?
            .join(rest),
        None => PathBuf::from(&value),
    };
    let path = if path.is_absolute() {
        path
    } else {
        root.join(path)
    };
    if !path.is_file() {
        return Err(format!(
            "git config user.signingkey names {}, which is not a file",
            path.display()
        ));
    }
    let public = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| first_token(&t))
        .or_else(|| {
            let mut p = path.clone().into_os_string();
            p.push(".pub");
            std::fs::read_to_string(PathBuf::from(p))
                .ok()
                .and_then(|t| first_token(&t))
        });
    Ok(SigningKey {
        source: KeySource::File(path),
        key_type: public,
    })
}

/// A private scratch directory, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Scratch, String> {
        let mut bytes = [0u8; 8];
        let _ = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes));
        let tag: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let dir = std::env::temp_dir().join(format!(
            "urzua-sshsig-{}-{}-{tag}",
            std::process::id(),
            crate::now_unix()
        ));
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder
            .create(&dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
        Ok(Scratch(dir))
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let p = self.0.join(name);
        let mut f = std::fs::File::create(&p).map_err(|e| e.to_string())?;
        f.write_all(bytes).map_err(|e| e.to_string())?;
        Ok(p)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs `ssh-keygen` with no terminal input, bounded by `limit`; the exit
/// status and stderr on completion.
fn ssh_keygen(
    args: &[&std::ffi::OsStr],
    stdin: Option<&Path>,
    limit: Duration,
) -> Result<(bool, String), String> {
    let mut cmd = Command::new("ssh-keygen");
    cmd.args(args).stdout(Stdio::null()).stderr(Stdio::piped());
    match stdin {
        Some(p) => {
            cmd.stdin(std::fs::File::open(p).map_err(|e| e.to_string())?);
        }
        None => {
            cmd.stdin(Stdio::null());
        }
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("ssh-keygen could not be run: {e}"))?;
    let mut stderr = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(e) = stderr.as_mut() {
            let _ = e.read_to_string(&mut s);
        }
        s
    });
    let deadline = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "ssh-keygen did not finish within {} seconds",
                    limit.as_secs()
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => return Err(format!("ssh-keygen could not be waited on: {e}")),
        }
    };
    let err = reader.join().unwrap_or_default();
    Ok((status.success(), err.trim().to_string()))
}

/// Signs `payload` with `key` in `namespace`: the armored signature, or why it
/// could not be made. A literal key, or a public key file, is signed with by
/// ssh-agent, as git does.
pub fn sign(key: &SigningKey, namespace: &str, payload: &[u8]) -> Result<String, String> {
    let scratch = Scratch::new()?;
    let data = scratch.write("payload", payload)?;
    let (key_file, agent_only) = match &key.source {
        KeySource::File(p) => (p.clone(), false),
        KeySource::Literal(k) => (scratch.write("key.pub", format!("{k}\n").as_bytes())?, true),
    };
    let mut args: Vec<&std::ffi::OsStr> = vec![
        "-Y".as_ref(),
        "sign".as_ref(),
        "-n".as_ref(),
        namespace.as_ref(),
        "-f".as_ref(),
        key_file.as_os_str(),
    ];
    if agent_only {
        args.push("-U".as_ref());
    }
    args.push(data.as_os_str());
    let (ok, err) = ssh_keygen(&args, None, SIGN_TIMEOUT)?;
    if !ok {
        return Err(format!("ssh-keygen -Y sign failed: {err}"));
    }
    let mut sig = data.into_os_string();
    sig.push(".sig");
    std::fs::read_to_string(PathBuf::from(sig))
        .map_err(|e| format!("ssh-keygen wrote no signature: {e}"))
}

/// A public key as a host lists it, reduced to `<type> <base64>`, or `None`
/// when it is not one: only that shape enters an allowed-signers file, so a
/// listed key cannot carry options or a second line.
pub fn plain_public_key(text: &str) -> Option<String> {
    let mut parts = text.split_whitespace();
    let (kind, blob) = (parts.next()?, parts.next()?);
    let kind_ok = !kind.is_empty()
        && kind
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-@.".contains(c))
        && (kind.starts_with("ssh-") || kind.starts_with("sk-") || kind.starts_with("ecdsa-"));
    let blob_ok = !blob.is_empty()
        && blob
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c));
    (kind_ok && blob_ok).then(|| format!("{kind} {blob}"))
}

/// Whether `login` is a plain host login: letters, digits and hyphens. Only
/// such a name is an allowed-signers principal, where `*` and `?` are
/// patterns.
pub fn plain_login(login: &str) -> bool {
    !login.is_empty()
        && login.len() <= 64
        && login.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Verifies that `signature` over `payload` in `namespace` was made by one of
/// `keys`, as `login`. `Ok(())` only when ssh-keygen says so.
pub fn verify(
    login: &str,
    keys: &[String],
    namespace: &str,
    payload: &[u8],
    signature: &str,
) -> Result<(), String> {
    if !plain_login(login) {
        return Err(format!("'{login}' is not a plain login"));
    }
    let lines: Vec<String> = keys
        .iter()
        .filter_map(|k| plain_public_key(k))
        .map(|k| format!("{login} namespaces=\"{namespace}\" {k}\n"))
        .collect();
    if lines.is_empty() {
        return Err(format!("no SSH signing key is listed for '{login}'"));
    }
    let scratch = Scratch::new()?;
    let allowed = scratch.write("allowed_signers", lines.concat().as_bytes())?;
    let sig = scratch.write("payload.sig", signature.as_bytes())?;
    let data = scratch.write("payload", payload)?;
    let args: Vec<&std::ffi::OsStr> = vec![
        "-Y".as_ref(),
        "verify".as_ref(),
        "-f".as_ref(),
        allowed.as_os_str(),
        "-I".as_ref(),
        login.as_ref(),
        "-n".as_ref(),
        namespace.as_ref(),
        "-s".as_ref(),
        sig.as_os_str(),
    ];
    let (ok, err) = ssh_keygen(&args, Some(&data), VERIFY_TIMEOUT)?;
    if ok {
        Ok(())
    } else {
        Err(format!(
            "the signature does not verify against {}'s listed SSH signing keys ({})",
            login,
            err.lines().last().unwrap_or("ssh-keygen gave no reason")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_key_enters_allowed_signers() {
        assert_eq!(
            plain_public_key("ssh-ed25519 AAAAC3Nz+/= comment here").as_deref(),
            Some("ssh-ed25519 AAAAC3Nz+/=")
        );
        assert!(plain_public_key("cert-authority ssh-ed25519 AAAA").is_none());
        assert!(
            plain_public_key("ssh-ed25519 AAAA\nx ssh-rsa BBBB").is_some_and(|k| !k.contains('\n'))
        );
        assert!(plain_public_key("ssh-ed25519").is_none());
        assert!(plain_login("alice-1") && !plain_login("*") && !plain_login("a,b"));
    }
}
