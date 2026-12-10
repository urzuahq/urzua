//! `urzua doctor`'s `pr-author-evidence` check (`MILE-387`, `SPEC-15`): a
//! workflow step that opens pull requests as an App or the workflow's own
//! token, while `authority.evidence` accepts only the author.
//!
//! Verifies: MILE-387

mod common;

use std::path::Path;
use std::process::Command;

const APP_STEP: &str = "      - id: app\n        uses: actions/create-github-app-token@v3\n";

fn config(authority: &str) -> String {
    format!(
        "schema_version: 2\nrules:\n  header.required-fields: error\n\
         record_types:\n  adr:\n    dir: docs/adr\n    prefix: ADR\n    required_fields: [Status]\n    \
         header_shape: yaml-frontmatter\n{authority}"
    )
}

const GATED: &str = "authority:\n  decider_table: base\n  waivable: never\n  deciders:\n    maintainers: {logins: [alice]}\n  gates:\n    - {paths: [\".urzua/config.yaml\"], by: maintainers}\n";

fn repo(name: &str, authority: &str, workflow: &str, knope: Option<&str>) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-doctor-prev-{name}"));
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.join(".github/workflows")).unwrap();
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&dir)
        .status()
        .unwrap()
        .success());
    std::fs::write(dir.join(".urzua/config.yaml"), config(authority)).unwrap();
    std::fs::write(dir.join(".github/workflows/release.yml"), workflow).unwrap();
    if let Some(k) = knope {
        std::fs::write(dir.join("knope.toml"), k).unwrap();
    }
    dir
}

fn findings(dir: &Path) -> Vec<String> {
    let out = common::urzua()
        .arg("doctor")
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON on stdout");
    report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["check"] == "pr-author-evidence")
        .map(|c| {
            assert_eq!(c["status"], "warn");
            c["message"].as_str().unwrap().to_string()
        })
        .collect()
}

fn workflow(steps: &str) -> String {
    format!("on: push\njobs:\n  release:\n    runs-on: ubuntu-latest\n    steps:\n{steps}")
}

fn gh_pr_with(token: &str) -> String {
    format!(
        "{APP_STEP}      - name: open the pull request\n        env:\n          GH_TOKEN: {token}\n        run: gh pr create --fill\n"
    )
}

#[test]
fn a_gh_pr_create_step_under_an_app_token_is_named_with_both_remedies() {
    let dir = repo(
        "app",
        GATED,
        &workflow(&gh_pr_with("${{ steps.app.outputs.token }}")),
        None,
    );
    let f = findings(&dir);
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains(".github/workflows/release.yml"), "{}", f[0]);
    assert!(f[0].contains("job `release`"), "{}", f[0]);
    assert!(f[0].contains("`open the pull request`"), "{}", f[0]);
    assert!(f[0].contains("an App token"), "{}", f[0]);
    assert!(
        f[0].contains("add `pr-approver` to `authority.evidence`"),
        "{}",
        f[0]
    );
    assert!(f[0].contains("under a person's identity"), "{}", f[0]);
}

#[test]
fn the_token_is_read_from_the_value_expression_not_the_variable_name() {
    let dir = repo(
        "name",
        GATED,
        &workflow(&format!(
            "{APP_STEP}      - run: gh pr create --fill\n        env:\n          GITHUB_TOKEN: ${{{{ steps.app.outputs.token }}}}\n"
        )),
        None,
    );
    assert!(findings(&dir)[0].contains("an App token"));
}

#[test]
fn job_and_workflow_level_env_and_with_token_are_read_in_order() {
    let wf = "on: push\nenv:\n  GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}\njobs:\n  a:\n    runs-on: x\n    steps:\n      - run: gh pr create\n  b:\n    runs-on: x\n    env:\n      GH_TOKEN: ${{ secrets.PAT }}\n    steps:\n      - run: gh pr create\n  c:\n    runs-on: x\n    steps:\n      - uses: peter-evans/create-pull-request@v7\n  d:\n    runs-on: x\n    steps:\n      - uses: peter-evans/create-pull-request@v7\n        with:\n          token: ${{ secrets.PAT }}\n";
    let f = findings(&repo("levels", GATED, wf, None));
    assert_eq!(f.len(), 2, "{f:?}");
    assert!(f[0].contains("job `a`") && f[0].contains("workflow's own token"));
    assert!(f[1].contains("job `c`") && f[1].contains("workflow's own token"));
}

#[test]
fn a_knope_workflow_with_a_create_pull_request_step_counts() {
    let knope = "[[workflows]]\nname = \"release\"\n\n[[workflows.steps]]\ntype = \"CreatePullRequest\"\nbase = \"main\"\n\n[[workflows]]\nname = \"prepare\"\n\n[[workflows.steps]]\ntype = \"Command\"\ncommand = \"true\"\n";
    let steps = format!(
        "{APP_STEP}      - name: prepare\n        run: knope prepare\n        env:\n          GITHUB_TOKEN: ${{{{ steps.app.outputs.token }}}}\n      - name: release\n        run: knope release\n        env:\n          GITHUB_TOKEN: ${{{{ steps.app.outputs.token }}}}\n"
    );
    let f = findings(&repo("knope", GATED, &workflow(&steps), Some(knope)));
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("`release`"), "{}", f[0]);
}

#[test]
fn every_other_case_reports_nothing() {
    let app = workflow(&gh_pr_with("${{ steps.app.outputs.token }}"));
    let with_approver = GATED.replace("  gates:", "  evidence: [pr-author, pr-approver]\n  gates:");
    let author_only = GATED.replace("  gates:", "  evidence: [pr-author]\n  gates:");
    let no_gates =
        "authority:\n  decider_table: base\n  deciders:\n    maintainers: {logins: [alice]}\n";
    let mints_for_other_use = workflow(&format!(
        "{APP_STEP}      - run: git push\n        env:\n          GH_TOKEN: ${{{{ steps.app.outputs.token }}}}\n"
    ));
    let person = workflow(&gh_pr_with("${{ secrets.PERSON_PAT }}"));
    assert!(findings(&repo("approver", &with_approver, &app, None)).is_empty());
    assert!(findings(&repo("noauth", "", &app, None)).is_empty());
    assert!(findings(&repo("nogates", no_gates, &app, None)).is_empty());
    assert!(findings(&repo("other-use", GATED, &mints_for_other_use, None)).is_empty());
    assert!(findings(&repo("person", GATED, &person, None)).is_empty());
    assert_eq!(
        findings(&repo("author-only", &author_only, &app, None)).len(),
        1
    );
}
