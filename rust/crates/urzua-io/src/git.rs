//! The one place this workspace starts a `git` process.
//!
//! Every caller (discovery, blame, the harness, `new`, `doctor`, `fix`) builds a
//! [`GitRun`] and reads the process's [`Output`] or its [`Child`]. The runner
//! owns only the mechanics: the arguments, working directory, environment and
//! stdin it was given, in the order it was given them, and how the pipes are
//! wired. What a spawn failure or a non-zero exit is *called* in a message stays
//! with each caller, because those wordings are part of the tool's output.
//!
//! A test (`git_is_spawned_in_one_place`, in the CLI's integration tests) fails
//! when any other production source file starts git directly.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

/// Why a [`GitRun::output`] call produced no [`Output`]: git did not start, or
/// it started and its result could not be collected. Callers that word the two
/// differently match on it; the rest turn either into the `io::Error`.
#[derive(Debug)]
pub enum RunError {
    Spawn(std::io::Error),
    Wait(std::io::Error),
}

impl RunError {
    /// The underlying I/O error, whichever step failed.
    pub fn into_io(self) -> std::io::Error {
        match self {
            RunError::Spawn(e) | RunError::Wait(e) => e,
        }
    }
}

/// One `git` invocation, described and not yet started.
///
/// Arguments are passed through exactly as added: the runner inserts none of its
/// own (no `--no-optional-locks`, no `-C`, no `--literal-pathspecs`), and it
/// changes no environment variable the caller did not name.
#[derive(Default)]
pub struct GitRun {
    args: Vec<OsString>,
    cwd: Option<PathBuf>,
    set_env: Vec<(String, String)>,
    unset_env: Vec<String>,
    config: Vec<Setting>,
    stdin: Option<Vec<u8>>,
    discard_stderr: bool,
    own_group: bool,
}

impl GitRun {
    pub fn new() -> Self {
        Self::default()
    }

    /// A run whose output urzua judges by: what a repository's own settings or
    /// refs could make it say otherwise is pinned.
    pub fn judged() -> Self {
        Self::new().args([
            "--no-replace-objects",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "diff.orderFile=/dev/null",
        ])
    }

    /// Appends one argument.
    pub fn arg(mut self, arg: impl AsRef<OsStr>) -> Self {
        self.args.push(arg.as_ref().to_os_string());
        self
    }

    /// Appends arguments, in order.
    pub fn args<S: AsRef<OsStr>>(mut self, args: impl IntoIterator<Item = S>) -> Self {
        self.args
            .extend(args.into_iter().map(|a| a.as_ref().to_os_string()));
        self
    }

    /// Appends `-C <dir>` (git's own change-directory option) at this point in
    /// the argument list.
    pub fn dash_c(self, dir: &Path) -> Self {
        self.arg("-C").arg(dir)
    }

    /// Runs git with `dir` as its working directory (the process's own when not
    /// given).
    pub fn cwd(mut self, dir: &Path) -> Self {
        self.cwd = Some(dir.to_path_buf());
        self
    }

    /// Sets an environment variable for this process only.
    pub fn env(mut self, key: &str, value: &str) -> Self {
        self.set_env.push((key.to_string(), value.to_string()));
        self
    }

    /// Removes an environment variable for this process only.
    pub fn env_remove(mut self, key: &str) -> Self {
        self.unset_env.push(key.to_string());
        self
    }

    /// Removes every variable in [`REPOSITORY_ENV`], so the directory git runs
    /// in (or `--git-dir`) alone names the repository, work tree and index.
    pub fn without_repository_env(mut self) -> Self {
        self.unset_env
            .extend(REPOSITORY_ENV.iter().map(|v| v.to_string()));
        self
    }

    /// Gives this run the `settings`, passed as [`confine`] passes them.
    pub(crate) fn config(mut self, settings: &[Setting]) -> Self {
        self.config.extend_from_slice(settings);
        self
    }

    /// Feeds `bytes` on git's stdin (it is closed when they are written). Without
    /// this, stdin is `/dev/null`, as for `Command::output`.
    pub fn stdin(mut self, bytes: &[u8]) -> Self {
        self.stdin = Some(bytes.to_vec());
        self
    }

    /// Throws git's stderr away instead of capturing it.
    pub fn discard_stderr(mut self) -> Self {
        self.discard_stderr = true;
        self
    }

    /// Captures git's stderr, undoing an earlier `discard_stderr`.
    pub fn capture_stderr(mut self) -> Self {
        self.discard_stderr = false;
        self
    }

    /// Starts git as the leader of a new process group, so a supervisor can
    /// stop it and everything it started at once (Unix only; ignored elsewhere).
    pub fn own_process_group(mut self) -> Self {
        self.own_group = true;
        self
    }

    /// The command with its arguments, directory and environment, and nothing
    /// else set. This is the only `Command::new("git")` in production code.
    fn command(&self) -> Command {
        let mut cmd = Command::new("git");
        cmd.args(&self.args);
        if let Some(dir) = &self.cwd {
            cmd.current_dir(dir);
        }
        for (key, value) in &self.set_env {
            cmd.env(key, value);
        }
        for key in &self.unset_env {
            cmd.env_remove(key);
        }
        let mut settings = self.config.clone();
        if let Some(confined) = confined_settings(self.target()) {
            settings.extend(confined);
            for key in REPOSITORY_ENV {
                cmd.env_remove(key);
            }
            for (key, value) in CONFINED_ENV {
                cmd.env(key, value);
            }
        }
        add_config_env(&mut cmd, &settings);
        #[cfg(unix)]
        if self.own_group {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        cmd
    }

    /// The directory git runs in: each `-C` among git's own options, before
    /// the subcommand, joined onto the working directory. A `-C` after the
    /// subcommand is that command's argument.
    fn target(&self) -> Option<PathBuf> {
        let mut dir = self.cwd.clone().or_else(|| std::env::current_dir().ok())?;
        let mut args = self.args.iter();
        while let Some(arg) = args.next() {
            if arg == "-C" {
                dir = dir.join(args.next()?);
            } else if TAKES_VALUE.iter().any(|o| arg == *o) {
                args.next();
            } else if !arg.as_encoded_bytes().starts_with(b"-") {
                break;
            }
        }
        Some(dir)
    }

    /// Runs git to completion and collects its stdout and stderr. The stdin
    /// bytes are written on their own thread, so a full output pipe cannot block
    /// them. A non-zero exit is an `Ok` output: reading its status is the
    /// caller's job.
    pub fn output(self) -> Result<Output, RunError> {
        let mut cmd = self.command();
        cmd.stdout(Stdio::piped())
            .stderr(if self.discard_stderr {
                Stdio::null()
            } else {
                Stdio::piped()
            })
            .stdin(if self.stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            });
        let mut child = cmd.spawn().map_err(RunError::Spawn)?;
        let input = self.stdin.as_deref().zip(child.stdin.take());
        std::thread::scope(|scope| {
            if let Some((bytes, mut pipe)) = input {
                scope.spawn(move || {
                    // A broken pipe means git exited early; its status says why.
                    let _ = pipe.write_all(bytes);
                });
            }
            child.wait_with_output().map_err(RunError::Wait)
        })
    }

    /// Starts git with no stdin and the given stdout and stderr, for a caller
    /// that supervises the process itself (a bounded `fetch`).
    pub fn spawn(self, stdout: Stdio, stderr: Stdio) -> std::io::Result<Child> {
        let mut cmd = self.command();
        cmd.stdin(Stdio::null()).stdout(stdout).stderr(stderr);
        cmd.spawn()
    }
}

/// git's own options, other than `-C`, whose value is the next argument.
const TAKES_VALUE: &[&str] = &[
    "-c",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--config-env",
    "--attr-source",
];

/// One configuration setting, key and value kept apart and as bytes, so a key
/// holding `=` or bytes that are not UTF-8 reaches git exactly.
pub(crate) type Setting = (OsString, OsString);

/// Trees whose content is untrusted (a commit checked out to be judged), each
/// with the settings every git run inside it gets, so no command the
/// repository's config names by a path relative to that tree runs (BUG-255).
static CONFINED: std::sync::Mutex<Vec<(PathBuf, Vec<Setting>)>> = std::sync::Mutex::new(Vec::new());

/// Gives every later git run inside `tree` the `settings`.
pub(crate) fn confine(tree: &Path, settings: Vec<Setting>) {
    let mut confined = CONFINED.lock().unwrap_or_else(|e| e.into_inner());
    confined.push((tree.to_path_buf(), settings));
}

/// Undoes [`confine`] for `tree`.
pub(crate) fn release(tree: &Path) {
    let mut confined = CONFINED.lock().unwrap_or_else(|e| e.into_inner());
    confined.retain(|(t, _)| t != tree);
}

/// Runs `f` with each git run inside `tree` asking the repository that is there,
/// whichever one the environment names.
pub fn apart<T>(tree: &Path, f: impl FnOnce() -> T) -> T {
    confine(tree, Vec::new());
    let result = f();
    release(tree);
    result
}

/// The settings for a run inside a confined tree, `None` when the run is in
/// none.
fn confined_settings(target: Option<PathBuf>) -> Option<Vec<Setting>> {
    let target = target?;
    let confined = CONFINED.lock().unwrap_or_else(|e| e.into_inner());
    let mut hit = false;
    let mut settings = Vec::new();
    for (tree, own) in confined.iter() {
        if target.starts_with(tree) {
            hit = true;
            settings.extend(own.iter().cloned());
        }
    }
    hit.then_some(settings)
}

/// The variables that point git at a repository, work tree, index or object
/// store other than the one its directory names: what `git rev-parse
/// --local-env-vars` lists, less the configuration variables, plus
/// `GIT_NAMESPACE`. A git hook inherits several (`GIT_DIR`, `GIT_INDEX_FILE`,
/// `GIT_WORK_TREE` under `git --work-tree`), and a run in a confined tree that
/// kept them would read or write the caller's repository (BUG-255).
pub const REPOSITORY_ENV: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_GRAFT_FILE",
    "GIT_SHALLOW_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX",
];

/// Set for every run in a confined tree: a missing object is not fetched,
/// since a fetch runs the remote's upload-pack or ssh command with the tree as
/// its working directory, where a relative one is a file the commit carries.
/// `GIT_NO_LAZY_FETCH` needs git 2.45; an empty `GIT_ALLOW_PROTOCOL` refuses
/// every transport on any older git.
const CONFINED_ENV: &[(&str, &str)] = &[("GIT_NO_LAZY_FETCH", "1"), ("GIT_ALLOW_PROTOCOL", "")];

const PARAMETERS: &str = "GIT_CONFIG_PARAMETERS";

/// Appends `settings` to `GIT_CONFIG_PARAMETERS` as `'key'='value'` pairs (the
/// form git 2.31 and later read, a key passed whole even when it holds `=`).
/// git reads that variable last, after `GIT_CONFIG_COUNT` and every file, so
/// these settings win over any inherited from a `git -c` parent (a hook or an
/// alias). A part that cannot be encoded exactly leaves a value git refuses.
fn add_config_env(cmd: &mut Command, settings: &[Setting]) {
    if settings.is_empty() {
        return;
    }
    let inherited = match cmd.get_envs().find(|(k, _)| *k == OsStr::new(PARAMETERS)) {
        Some((_, value)) => value.map(OsStr::to_os_string),
        None => std::env::var_os(PARAMETERS),
    };
    cmd.env(PARAMETERS, parameters(inherited.as_deref(), settings));
}

fn parameters(inherited: Option<&OsStr>, settings: &[Setting]) -> OsString {
    // An unterminated quote: git stops with "bogus format" and runs nothing.
    const REFUSED: &str = "'";
    let Some(mut out) = inherited.map_or(Some(Vec::new()), os_bytes) else {
        return OsString::from(REFUSED);
    };
    for (key, value) in settings {
        let (Some(key), Some(value)) = (os_bytes(key), os_bytes(value)) else {
            return OsString::from(REFUSED);
        };
        if !out.is_empty() {
            out.push(b' ');
        }
        sq_quote(&mut out, &key);
        out.push(b'=');
        sq_quote(&mut out, &value);
    }
    bytes_os(out).unwrap_or_else(|| OsString::from(REFUSED))
}

/// git's `sq_quote_buf`: single-quoted, with `'` and `!` written as `'\''`
/// and `'\!'`, which is what its parser undoes.
fn sq_quote(out: &mut Vec<u8>, bytes: &[u8]) {
    out.push(b'\'');
    for &b in bytes {
        if b == b'\'' || b == b'!' {
            out.extend_from_slice(b"'\\");
            out.push(b);
            out.push(b'\'');
        } else {
            out.push(b);
        }
    }
    out.push(b'\'');
}

#[cfg(unix)]
fn os_bytes(s: &OsStr) -> Option<Vec<u8>> {
    use std::os::unix::ffi::OsStrExt;
    Some(s.as_bytes().to_vec())
}

#[cfg(unix)]
fn bytes_os(bytes: Vec<u8>) -> Option<OsString> {
    use std::os::unix::ffi::OsStringExt;
    Some(OsString::from_vec(bytes))
}

/// Off Unix an environment value is not arbitrary bytes: only UTF-8 is
/// encoded, anything else is refused.
#[cfg(not(unix))]
fn os_bytes(s: &OsStr) -> Option<Vec<u8>> {
    s.to_str().map(|s| s.as_bytes().to_vec())
}

#[cfg(not(unix))]
fn bytes_os(bytes: Vec<u8>) -> Option<OsString> {
    String::from_utf8(bytes).ok().map(OsString::from)
}

/// git's stderr, lossily decoded and trimmed: the text callers put after
/// "failed:".
pub fn stderr_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_string()
}

/// stdout of `git -C <repo_root> <args>`: `could not run git: <error>` when git
/// does not start, `git <first argument> failed: <stderr>` on a non-zero exit.
pub fn stdout_in(repo_root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = GitRun::judged()
        .dash_c(repo_root)
        .args(args)
        .output()
        .map_err(|e| format!("could not run git: {}", e.into_io()))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(format!("git {} failed: {}", args[0], stderr_text(&out)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("urzua-git-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn stdin_bytes_reach_git() {
        let out = GitRun::new()
            .args(["hash-object", "--stdin"])
            .stdin(b"hello\n")
            .output()
            .unwrap();
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            "ce013625030ba8dba906f756967f9e9ca394464a"
        );
    }

    #[test]
    fn a_variable_is_set_for_the_one_process() {
        let out = GitRun::new()
            .args(["var", "GIT_AUTHOR_IDENT"])
            .env("GIT_AUTHOR_NAME", "Zed")
            .env("GIT_AUTHOR_EMAIL", "z@example.test")
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&out.stdout).starts_with("Zed <z@example.test>"));
    }

    #[test]
    fn a_non_zero_exit_is_an_output_not_an_error() {
        let dir = scratch("exit");
        let out = GitRun::new()
            .cwd(&dir)
            .env(
                "GIT_CEILING_DIRECTORIES",
                dir.parent().unwrap().to_str().unwrap(),
            )
            .args(["rev-parse", "--show-toplevel"])
            .discard_stderr()
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(out.stderr.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_working_directory_is_a_spawn_error() {
        let missing = std::env::temp_dir().join("urzua-git-no-such-dir-for-the-runner");
        let err = GitRun::new()
            .cwd(&missing)
            .args(["status"])
            .output()
            .unwrap_err();
        assert!(matches!(err, RunError::Spawn(_)), "{err:?}");
    }

    #[test]
    fn stdout_in_words_a_failure_by_the_first_argument_and_the_stderr() {
        let dir = scratch("stdout-in");
        let missing = dir.join("absent");
        let e = stdout_in(&missing, &["rev-parse", "HEAD"]).unwrap_err();
        assert!(e.starts_with("git rev-parse failed: "), "{e}");
        assert!(e.contains("absent"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn target_follows_only_a_dash_c_before_the_subcommand() {
        let base = std::env::temp_dir();
        let run = |args: &[&str]| GitRun::new().cwd(&base).args(args).target().unwrap();
        assert_eq!(run(&["-C", "a", "-C", "b", "status"]), base.join("a/b"));
        assert_eq!(
            run(&["-c", "x.y=z", "--git-dir", "g", "-C", "a", "log"]),
            base.join("a")
        );
        assert_eq!(run(&["-c", "-C", "log"]), base);
        assert_eq!(run(&["grep", "-C", "3", "x"]), base);
        assert_eq!(run(&["-C", "a", "grep", "-C", "3", "x"]), base.join("a"));
    }

    #[test]
    fn a_setting_is_quoted_as_git_quotes_it() {
        let settings = [(OsString::from("a.b=c.d"), OsString::from("it's !"))];
        assert_eq!(
            parameters(Some(OsStr::new("'x.y'='1'")), &settings),
            OsString::from("'x.y'='1' 'a.b=c.d'='it'\\''s '\\!''")
        );
        assert_eq!(parameters(None, &settings[..0]), OsString::new());
    }

    #[test]
    fn a_setting_wins_over_an_inherited_one_with_any_bytes() {
        let settings = [
            (OsString::from("x.k=e.v"), OsString::from("o'u!r\\")),
            (OsString::from("x.y"), OsString::from("")),
        ];
        let out = GitRun::new()
            .args(["config", "--get-all", "x.k=e.v"])
            .env("GIT_CONFIG_PARAMETERS", "'x.k=e.v'='theirs'")
            .config(&settings)
            .output()
            .unwrap();
        assert_eq!(out.stdout, b"theirs\no'u!r\\\n");
    }

    #[test]
    fn a_malformed_inherited_value_stops_git() {
        for inherited in ["'x.y'='open", "'x.y'='v'\\", "x"] {
            let out = GitRun::new()
                .args(["config", "--get", "x.y"])
                .env("GIT_CONFIG_PARAMETERS", inherited)
                .config(&[(OsString::from("x.y"), OsString::from("ours"))])
                .output()
                .unwrap();
            assert!(!out.status.success(), "{inherited}: {out:?}");
        }
    }
}
