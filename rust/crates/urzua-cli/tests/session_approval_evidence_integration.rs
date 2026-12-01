//! A decider's in-session approval as evidence for `diff.decider-required`:
//! the question route of `in_session: ask` signs the approved move
//! with the decider's SSH signing key and writes the attestation beside the
//! record; `check --base --actors` clears the move only when the signature
//! verifies against the login's listed keys and every claim matches. Real git,
//! the real binary, real `ssh-keygen`, throwaway keys.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

const CONFIG: &str = "schema_version: 2\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\"]\n    known_fields: [\"Accepted-on\"]\n    statuses:\n      values: [Proposed, Accepted, Rejected]\n      require:\n        - {when: [\"Accepted\"], fields: [\"Accepted-on\"]}\nrules:\n  date.field-valid:\n    level: error\n    date_fields: [\"Accepted-on\"]\n  diff.decider-required: {level: error, require_evidence: true}\nharness:\n  adapters: [claude-code]\n  guardrails:\n    acceptance: {enabled: true, in_session: ask}\n    protected-paths: {enabled: true}\nauthority:\n  decider_table: base\n  deciders:\n    maintainers: {logins: [@DECIDERS]}\n  gates:\n    - {type: adr, to: [Accepted, Rejected], by: maintainers}\n    - {paths: [\".urzua/config.yaml\"], by: maintainers}\n";

const PROPOSED: &str = "---\nStatus: Proposed\n---\n# ADR-1: A title\n\nprose\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-11-01 | Drafted. | **substantive** |\n";

const REC1: &str = "docs/adr/ADR-1-a.md";
const REC2: &str = "docs/adr/ADR-2-b.md";
const APP: &str = "agents-app[bot]";

fn config(deciders: &str) -> String {
    CONFIG.replace("@DECIDERS", deciders)
}

/// Git, ssh-keygen and urzua see only the fixture's configuration: no global
/// git config, and only the fixture's own agent, if it started one.
fn hermetic(cmd: &mut Command, home: &Path, sock: Option<&str>) {
    cmd.env("HOME", home)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env_remove("URZUA_HOOK_OVERRIDE");
    match sock {
        Some(s) => cmd.env("SSH_AUTH_SOCK", s),
        None => cmd.env_remove("SSH_AUTH_SOCK"),
    };
}

struct Fixture {
    dir: common::TempDir,
    home: common::TempDir,
    keys: common::TempDir,
    sock: Option<String>,
}

impl Fixture {
    fn git(&self, args: &[&str]) -> String {
        let mut cmd = Command::new("git");
        hermetic(&mut cmd, self.home.path(), self.sock.as_deref());
        let out = cmd
            .args(args)
            .current_dir(self.dir.path())
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.join(rel)
    }

    /// A fresh ed25519 key pair named `name`: the private key's path and the
    /// public key's text.
    fn keypair(&self, name: &str) -> (PathBuf, String) {
        let key = self.keys.join(name);
        let out = Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-C", name, "-f"])
            .arg(&key)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let public = std::fs::read_to_string(key.with_extension("pub")).unwrap();
        (key, public.trim().to_string())
    }

    fn use_signing_key(&self, key: &str) {
        self.git(&["config", "gpg.format", "ssh"]);
        self.git(&["config", "user.signingkey", key]);
    }

    fn hook(&self, event: &str, payload: &serde_json::Value) -> serde_json::Value {
        use std::io::Write;
        let gh = common::gh_login_dir("Alice");
        let mut cmd = common::urzua_as(&gh);
        hermetic(&mut cmd, self.home.path(), self.sock.as_deref());
        let mut child = cmd
            .args(["harness", "hook", "claude-code", event])
            .env("CLAUDE_PROJECT_DIR", self.dir.path())
            .current_dir(self.dir.path())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(payload.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        if text.trim().is_empty() {
            return serde_json::Value::Null;
        }
        serde_json::from_str(text.trim()).unwrap_or_else(|e| panic!("{e}: {text}"))
    }

    fn edit(&self, rel: &str, content: &str, call: &str) -> serde_json::Value {
        let p = serde_json::json!({
            "session_id": "s-1", "tool_use_id": call, "cwd": self.dir.path(),
            "permission_mode": "bypassPermissions", "hook_event_name": "PreToolUse",
            "tool_name": "Write",
            "tool_input": {"file_path": self.path(rel), "content": content},
        });
        self.hook("edit", &p)
    }

    /// The question route end to end, as `harness_ask_question_integration`
    /// drives it: the refused edit, the question asked and approved, and the
    /// retried edit, whose approved content is then written as the host would.
    /// The approved verdict's message.
    fn approve_in_session(&self, rel: &str) -> String {
        let content = std::fs::read_to_string(self.path(rel))
            .unwrap()
            .replace("Status: Proposed", "Status: Accepted");
        let refused = self.edit(rel, &content, "toolu_e1");
        let reason = refused["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap_or_else(|| panic!("{refused}"))
            .to_string();
        let from = reason.find("no answers field: ").expect(&reason) + "no answers field: ".len();
        let to = reason[from..].find(" If the person picks").expect(&reason) + from;
        let input: serde_json::Value = serde_json::from_str(&reason[from..to]).unwrap();
        let question = input["questions"][0]["question"]
            .as_str()
            .unwrap()
            .to_string();
        let approve = input["questions"][0]["options"][0]["label"]
            .as_str()
            .unwrap()
            .to_string();
        let ask = serde_json::json!({
            "session_id": "s-1", "tool_use_id": "toolu_q", "cwd": self.dir.path(),
            "permission_mode": "bypassPermissions", "hook_event_name": "PreToolUse",
            "tool_name": "AskUserQuestion", "tool_input": input,
        });
        assert_eq!(self.hook("question", &ask), serde_json::Value::Null);
        let mut response = input.clone();
        response["answers"] = serde_json::json!({ question: approve });
        response["annotations"] = serde_json::json!({});
        let answer = serde_json::json!({
            "session_id": "s-1", "tool_use_id": "toolu_q", "cwd": self.dir.path(),
            "permission_mode": "bypassPermissions", "hook_event_name": "PostToolUse",
            "tool_name": "AskUserQuestion", "tool_input": response.clone(), "tool_response": response,
        });
        self.hook("answer", &answer);
        let v = self.edit(rel, &content, "toolu_e2");
        let h = &v["hookSpecificOutput"];
        assert_eq!(h["permissionDecision"], "allow", "{v}");
        std::fs::write(
            self.path(rel),
            h["updatedInput"]["content"].as_str().unwrap(),
        )
        .unwrap();
        let said = h["permissionDecisionReason"]
            .as_str()
            .or_else(|| v["systemMessage"].as_str())
            .unwrap_or_default();
        format!("{said} {v}")
    }

    fn commit_all(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    fn approvals(&self) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(self.path(".urzua/approvals")) else {
            return Vec::new();
        };
        let mut v: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        v.sort();
        v
    }

    fn doctor(&self) -> serde_json::Value {
        let mut cmd = common::urzua();
        hermetic(&mut cmd, self.home.path(), self.sock.as_deref());
        let out = cmd
            .arg("doctor")
            .current_dir(self.dir.path())
            .output()
            .unwrap();
        let v: serde_json::Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"));
        v["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["check"] == "approval-signing-key")
            .cloned()
            .unwrap_or_else(|| panic!("no approval-signing-key check: {v}"))
    }

    /// The pull request check: an App author, no approvers, and the signing
    /// keys the host lists for each login.
    fn check(&self, keys: serde_json::Value) -> serde_json::Value {
        let actors = self.keys.join("actors.json");
        let body = serde_json::json!({
            "schema": 1, "pr_author": APP, "head_sha": "x", "approvers": [], "signing_keys": keys,
        });
        std::fs::write(&actors, body.to_string()).unwrap();
        let mut cmd = common::urzua();
        hermetic(&mut cmd, self.home.path(), self.sock.as_deref());
        let out = cmd
            .args(["check", "--base", "main", "--actors"])
            .arg(&actors)
            .current_dir(self.dir.path())
            .output()
            .unwrap();
        serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"))
    }
}

fn fixture(name: &str, base_deciders: &str) -> Fixture {
    let f = Fixture {
        dir: common::TempDir::new(&format!("urzua-sae-{name}")),
        home: common::TempDir::new("urzua-sae-home"),
        keys: common::TempDir::new("urzua-sae-keys"),
        sock: None,
    };
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(f.path(d)).unwrap();
    }
    f.git(&["init", "-q", "-b", "main"]);
    f.git(&["config", "user.email", "t@example.com"]);
    f.git(&["config", "user.name", "t"]);
    std::fs::write(f.path(".gitignore"), ".urzua/cache/\n").unwrap();
    std::fs::write(f.path(".urzua/config.yaml"), config(base_deciders)).unwrap();
    std::fs::write(f.path(REC1), PROPOSED).unwrap();
    std::fs::write(
        f.path(REC2),
        PROPOSED.replace("ADR-1: A title", "ADR-2: Another"),
    )
    .unwrap();
    f.commit_all("fixture");
    f.git(&["checkout", "-q", "-b", "feature"]);
    f
}

/// The decider findings, by record path.
fn decider_findings(v: &serde_json::Value, rel: &str) -> Vec<String> {
    v["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("{v}"))
        .iter()
        .filter(|f| f["rule"] == "diff.decider-required" && f["file"] == rel)
        .map(|f| f["message"].as_str().unwrap_or_default().to_string())
        .collect()
}

fn keys(login: &str, public: &str) -> serde_json::Value {
    serde_json::json!({ login: [public] })
}

#[test]
fn an_in_session_approval_signed_with_the_deciders_key_clears_an_app_authored_move() {
    let f = fixture("clears", "Alice");
    let (key, public) = f.keypair("alice");
    f.use_signing_key(&key.to_string_lossy());
    let said = f.approve_in_session(REC1);
    assert!(said.contains("A signed approval the pull request check verifies is written to .urzua/approvals/ADR-1-"), "{said}");
    assert_eq!(f.approvals().len(), 1);
    f.commit_all("accept ADR-1");
    let v = f.check(keys("alice", &public));
    assert!(decider_findings(&v, REC1).is_empty(), "{v}");
    // The same run with no key listed for the login leaves the move reported.
    let v = f.check(serde_json::json!({}));
    let found = decider_findings(&v, REC1);
    assert_eq!(found.len(), 1, "{v}");
    assert!(
        found[0].contains("lists no SSH signing key for 'Alice'"),
        "{found:?}"
    );
}

#[test]
fn a_key_held_only_by_ssh_agent_signs_as_git_does() {
    let mut f = fixture("agent", "Alice");
    let (key, public) = f.keypair("alice");
    let agent = Command::new("ssh-agent").arg("-s").output().unwrap();
    let env = String::from_utf8_lossy(&agent.stdout).to_string();
    let var = |name: &str| {
        let at = env.find(&format!("{name}=")).unwrap() + name.len() + 1;
        env[at..].split(';').next().unwrap().to_string()
    };
    struct Kill(String);
    impl Drop for Kill {
        fn drop(&mut self) {
            let _ = Command::new("kill").arg(&self.0).status();
        }
    }
    let _kill = Kill(var("SSH_AGENT_PID"));
    let sock = var("SSH_AUTH_SOCK");
    let added = Command::new("ssh-add")
        .arg(&key)
        .env("SSH_AUTH_SOCK", &sock)
        .output()
        .unwrap();
    assert!(added.status.success(), "{added:?}");
    std::fs::remove_file(&key).unwrap();
    f.use_signing_key(&format!("key::{public}"));
    f.sock = Some(sock);
    let said = f.approve_in_session(REC1);
    assert!(
        said.contains("A signed approval the pull request check verifies"),
        "{said}"
    );
    f.commit_all("accept ADR-1");
    assert!(decider_findings(&f.check(keys("Alice", &public)), REC1).is_empty());
}

#[test]
fn a_forged_copied_stale_or_tampered_attestation_leaves_the_move_reported() {
    // Forged: signed by a key the host does not list for the login.
    let f = fixture("forged", "Alice");
    let (_, alice_pub) = f.keypair("alice");
    let (mallory, _) = f.keypair("mallory");
    f.use_signing_key(&mallory.to_string_lossy());
    f.approve_in_session(REC1);
    f.commit_all("accept ADR-1 with another key");
    let found = decider_findings(&f.check(keys("Alice", &alice_pub)), REC1);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].contains("does not verify against Alice's listed SSH signing keys"),
        "{found:?}"
    );

    // Stale: a valid attestation, the record changed after it.
    let f = fixture("stale", "Alice");
    let (alice, alice_pub) = f.keypair("alice");
    f.use_signing_key(&alice.to_string_lossy());
    f.approve_in_session(REC1);
    f.commit_all("accept ADR-1");
    assert!(decider_findings(&f.check(keys("Alice", &alice_pub)), REC1).is_empty());
    let text = std::fs::read_to_string(f.path(REC1)).unwrap();
    std::fs::write(f.path(REC1), text.replace("prose", "prose changed later")).unwrap();
    f.commit_all("edit ADR-1 after the approval");
    let found = decider_findings(&f.check(keys("Alice", &alice_pub)), REC1);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].contains("is not the content that was signed"),
        "{found:?}"
    );

    // Copied: the same attestation under another record's name, that record
    // moved by hand.
    let f = fixture("copied", "Alice");
    let (alice, alice_pub) = f.keypair("alice");
    f.use_signing_key(&alice.to_string_lossy());
    f.approve_in_session(REC1);
    let original = f.approvals().remove(0);
    let copy = f.path(".urzua/approvals/ADR-2-0123456789ab.json");
    std::fs::copy(&original, &copy).unwrap();
    let two = std::fs::read_to_string(f.path(REC2)).unwrap();
    std::fs::write(
        f.path(REC2),
        two.replace("Status: Proposed", "Status: Accepted"),
    )
    .unwrap();
    f.commit_all("accept ADR-1, and ADR-2 by hand with a copied attestation");
    let v = f.check(keys("Alice", &alice_pub));
    assert!(decider_findings(&v, REC1).is_empty(), "{v}");
    let found = decider_findings(&v, REC2);
    assert_eq!(found.len(), 1, "{v}");
    assert!(
        found[0].contains("it approves 'docs/adr/ADR-1-a.md', not this record"),
        "{found:?}"
    );

    // Tampered: the payload edited after signing.
    let f = fixture("tampered", "Alice");
    let (alice, alice_pub) = f.keypair("alice");
    f.use_signing_key(&alice.to_string_lossy());
    f.approve_in_session(REC1);
    let file = f.approvals().remove(0);
    let mut att: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let payload = att["payload"]
        .as_str()
        .unwrap()
        .replace("\"date\":\"", "\"date\":\"1");
    att["payload"] = serde_json::json!(payload);
    std::fs::write(&file, att.to_string()).unwrap();
    f.commit_all("accept ADR-1 with an edited payload");
    let found = decider_findings(&f.check(keys("Alice", &alice_pub)), REC1);
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("does not verify"), "{found:?}");
}

#[test]
fn a_signer_only_the_heads_table_names_does_not_clear_a_move_judged_by_the_base() {
    // The base names Bob; the pull request's own table names Alice, who
    // approves in the session with a valid key.
    let f = fixture("head-only", "Bob");
    std::fs::write(f.path(".urzua/config.yaml"), config("Alice")).unwrap();
    f.commit_all("name Alice in the head's table");
    let (alice, alice_pub) = f.keypair("alice");
    f.use_signing_key(&alice.to_string_lossy());
    f.approve_in_session(REC1);
    f.commit_all("accept ADR-1");
    let found = decider_findings(&f.check(keys("Alice", &alice_pub)), REC1);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("its signer 'Alice' is not in the decider group 'maintainers' of the base revision's table"),
        "{found:?}"
    );
}

#[test]
fn with_no_signing_key_the_move_is_written_and_ci_still_reports_it_and_says_why() {
    let f = fixture("no-key", "Alice");
    let said = f.approve_in_session(REC1);
    assert!(said.contains("No evidence for the pull request check was written: no SSH signing key is configured (git config gpg.format is not set to ssh)"), "{said}");
    let written = std::fs::read_to_string(f.path(REC1)).unwrap();
    assert!(
        written.contains("Status: Accepted")
            && written.contains("Recorded as approved in an agent session")
    );
    assert!(f.approvals().is_empty());
    f.commit_all("accept ADR-1");
    let found = decider_findings(&f.check(serde_json::json!({})), REC1);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].contains("no signed session approval of this move is in .urzua/approvals"),
        "{found:?}"
    );
}

#[test]
fn a_session_approval_never_clears_a_protected_path() {
    let f = fixture("path", "Alice");
    let (alice, alice_pub) = f.keypair("alice");
    f.use_signing_key(&alice.to_string_lossy());
    f.approve_in_session(REC1);
    let cfg = std::fs::read_to_string(f.path(".urzua/config.yaml")).unwrap();
    std::fs::write(f.path(".urzua/config.yaml"), format!("{cfg}# changed\n")).unwrap();
    f.commit_all("accept ADR-1 and change the configuration");
    let v = f.check(keys("Alice", &alice_pub));
    assert!(decider_findings(&v, REC1).is_empty(), "{v}");
    assert_eq!(decider_findings(&v, ".urzua/config.yaml").len(), 1, "{v}");
}

#[test]
fn an_attestation_an_earlier_change_committed_does_not_clear_this_changes_move() {
    // A valid attestation of the very content this change writes, but
    // committed on the base by an earlier change.
    let f = fixture("replay", "Alice");
    let (alice, alice_pub) = f.keypair("alice");
    f.use_signing_key(&alice.to_string_lossy());
    f.approve_in_session(REC1);
    let accepted = std::fs::read_to_string(f.path(REC1)).unwrap();
    std::fs::write(f.path(REC1), PROPOSED).unwrap();
    f.git(&["checkout", "-q", "main"]);
    f.commit_all("an approval committed with the record left at Proposed");
    f.git(&["checkout", "-q", "-b", "replay"]);
    std::fs::write(f.path(REC1), accepted).unwrap();
    f.commit_all("accept ADR-1, reusing the earlier approval");
    let found = decider_findings(&f.check(keys("Alice", &alice_pub)), REC1);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("no signed session approval of this move is in .urzua/approvals"),
        "{found:?}"
    );
}

#[test]
fn a_validly_signed_approval_of_another_kind_is_not_read_as_a_status_move() {
    let f = fixture("kind", "Alice");
    let (alice, alice_pub) = f.keypair("alice");
    f.use_signing_key(&alice.to_string_lossy());
    f.approve_in_session(REC1);
    let file = f.approvals().remove(0);
    let mut att: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let payload = att["payload"]
        .as_str()
        .unwrap()
        .replace("\"kind\":\"status\"", "\"kind\":\"path\"");
    let data = f.keys.join("payload");
    std::fs::write(&data, &payload).unwrap();
    let signed = Command::new("ssh-keygen")
        .args(["-Y", "sign", "-n", "urzua-approval", "-f"])
        .arg(&alice)
        .arg(&data)
        .output()
        .unwrap();
    assert!(signed.status.success(), "{signed:?}");
    att["payload"] = serde_json::json!(payload);
    att["signature"] =
        serde_json::json!(std::fs::read_to_string(f.keys.join("payload.sig")).unwrap());
    std::fs::write(&file, att.to_string()).unwrap();
    f.commit_all("accept ADR-1 with an approval of another kind");
    let found = decider_findings(&f.check(keys("Alice", &alice_pub)), REC1);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("it approves a 'path', and this build reads only 'status' approvals"),
        "{found:?}"
    );
}

#[test]
fn doctor_says_whether_an_approval_signing_key_is_configured_and_what_it_proves() {
    let f = fixture("doctor", "Alice");
    let none = f.doctor();
    assert_eq!(none["status"], "warn", "{none}");
    assert!(
        none["message"]
            .as_str()
            .unwrap()
            .contains("no approval signing key is configured"),
        "{none}"
    );
    let (alice, _) = f.keypair("alice");
    f.use_signing_key(&alice.to_string_lossy());
    let plain = f.doctor();
    let said = plain["message"].as_str().unwrap();
    assert_eq!(plain["status"], "ok", "{plain}");
    assert!(
        said.contains("(ssh-ed25519)")
            && said.contains("an agent on the same machine can sign with it"),
        "{said}"
    );
    f.use_signing_key("key::sk-ssh-ed25519@openssh.com AAAAGnNrLXNzaC1lZDI1NTE5QG9wZW5zc2guY29t");
    let presence = f.doctor();
    let said = presence["message"].as_str().unwrap();
    assert!(
        said.contains("a presence key: each signature needs a touch"),
        "{said}"
    );
}
