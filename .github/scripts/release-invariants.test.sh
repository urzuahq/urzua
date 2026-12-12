#!/usr/bin/env bash
# Planted-violation coverage for release-invariants.sh (AGENTS.md): each case
# asserted in both directions, so a guard that always passes fails this.
set -uo pipefail

guard="$(dirname "$0")/release-invariants.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail=0

# Cases 1 and 2 must not depend on this repository's own workflows.
mkdir -p "$tmp/no-workflows"
versions() { "$guard" "$1" "$2" "$3" "$tmp/no-workflows"; }

expect() {
  local want="$1" desc="$2"; shift 2
  "$@" >/dev/null 2>&1
  local got=$?
  if [ "$got" -ne "$want" ]; then
    echo "  FAIL  $desc (want exit $want, got $got)"
    fail=1
  else
    echo "  ok    $desc"
  fi
}

manifest() { printf 'version = "%s"\n' "$1" > "$2"; }

# --- 1. manifest version against the newest tag, while fragments pend

fresh=$tmp/matching; mkdir -p "$fresh/.changeset"
printf -- '---\ndefault: patch\n---\n\nA fix.\n' > "$fresh/.changeset/a.md"
manifest "0.3.0" "$fresh/Cargo.toml"
expect 0 "manifest matches the newest tag with fragments pending" \
  versions "$fresh/.changeset" "$fresh/Cargo.toml" "v0.3.0"

leaked=$tmp/leaked; mkdir -p "$leaked/.changeset"
printf -- '---\ndefault: patch\n---\n\nA fix.\n' > "$leaked/.changeset/a.md"
manifest "0.4.0" "$leaked/Cargo.toml"
expect 1 "a release-prep bump ahead of its tag, with fragments pending (BUG-92)" \
  versions "$leaked/.changeset" "$leaked/Cargo.toml" "v0.3.0"

inflight=$tmp/inflight; mkdir -p "$inflight/.changeset"
manifest "0.4.0" "$inflight/Cargo.toml"
expect 0 "the same bump is legitimate once the fragments are consumed" \
  versions "$inflight/.changeset" "$inflight/Cargo.toml" "v0.3.0"

notag=$tmp/notag; mkdir -p "$notag/.changeset"
printf -- '---\ndefault: patch\n---\n\nA fix.\n' > "$notag/.changeset/a.md"
manifest "0.3.0" "$notag/Cargo.toml"
expect 1 "an undeterminable tag is not agreement" \
  versions "$notag/.changeset" "$notag/Cargo.toml" ""

# --- 2. a fragment's declared level against its own prose

major=$tmp/major; mkdir -p "$major/.changeset"
printf -- '---\ndefault: major\n---\n\n**Breaking: the config is now YAML.**\n' > "$major/.changeset/a.md"
manifest "0.3.0" "$major/Cargo.toml"
expect 0 "a breaking change declaring major" \
  versions "$major/.changeset" "$major/Cargo.toml" "v0.3.0"

mislevelled=$tmp/mislevelled; mkdir -p "$mislevelled/.changeset"
printf -- '---\ndefault: minor\n---\n\n**Breaking: the config is now YAML.**\n' > "$mislevelled/.changeset/a.md"
manifest "0.3.0" "$mislevelled/Cargo.toml"
expect 1 "a breaking change declaring minor ships as a patch pre-1.0" \
  versions "$mislevelled/.changeset" "$mislevelled/Cargo.toml" "v0.3.0"

nonbreaking=$tmp/nonbreaking; mkdir -p "$nonbreaking/.changeset"
printf -- '---\ndefault: patch\n---\n\nA fix that mentions nothing alarming.\n' > "$nonbreaking/.changeset/a.md"
manifest "0.3.0" "$nonbreaking/Cargo.toml"
expect 0 "an ordinary patch fragment" \
  versions "$nonbreaking/.changeset" "$nonbreaking/Cargo.toml" "v0.3.0"

# The level is read by key, not from a fixed line: `closes` may come first.
reordered=$tmp/reordered; mkdir -p "$reordered/.changeset"
printf -- '---\ncloses: []\ndefault: minor\n---\n\n**Breaking: the config is now YAML.**\n' > "$reordered/.changeset/a.md"
manifest "0.3.0" "$reordered/Cargo.toml"
expect 1 "a breaking change declaring minor, with closes listed before default" \
  versions "$reordered/.changeset" "$reordered/Cargo.toml" "v0.3.0"

reordered_ok=$tmp/reordered_ok; mkdir -p "$reordered_ok/.changeset"
printf -- '---\ncloses: []\ndefault: major\n---\n\n**Breaking: the config is now YAML.**\n' > "$reordered_ok/.changeset/a.md"
manifest "0.3.0" "$reordered_ok/Cargo.toml"
expect 0 "a breaking change declaring major, with closes listed before default" \
  versions "$reordered_ok/.changeset" "$reordered_ok/Cargo.toml" "v0.3.0"

# The guard fired on its own changeset, which described breaking changes
# without declaring one. A mention is not a declaration.
mention=$tmp/mention; mkdir -p "$mention/.changeset"
printf -- '---\ndefault: patch\n---\n\nChecks that a changeset describing a breaking change declares major.\n' > "$mention/.changeset/a.md"
manifest "0.3.0" "$mention/Cargo.toml"
expect 0 "prose about breaking changes is not a breaking change" \
  versions "$mention/.changeset" "$mention/Cargo.toml" "v0.3.0"

# --- 3. a workflow's git identity must belong to a GitHub account

identity() {
  local dir=$tmp/wf-$1; mkdir -p "$dir/.changeset" "$dir/wf"
  manifest "0.3.0" "$dir/Cargo.toml"
  printf '%s\n' "$2" > "$dir/wf/w.yml"
  WF_DIR=$dir
}
wf_guard() { "$guard" "$WF_DIR/.changeset" "$WF_DIR/Cargo.toml" "v0.3.0" "$WF_DIR/wf"; }

# The token step the run-time cases share.
token_step='      - id: app-token
        uses: actions/create-github-app-token@v3'

identity old '        run: |
          git config user.name "urzua-release-bot"
          git config user.email "urzua-release-bot@users.noreply.github.com"'
expect 1 "the unlinked release-bot identity" wf_guard

identity actions '        run: |
          git config user.name "github-actions[bot]"
          git config user.email "41898282+github-actions[bot]@users.noreply.github.com"'
expect 0 "the github-actions[bot] identity with its id" wf_guard

identity noid '        run: git config user.email "urzua-release[bot]@users.noreply.github.com"'
expect 1 "a bot noreply address without the id prefix" wf_guard

identity human '        run: git config --global user.email someone@example.com'
expect 1 "an arbitrary literal email" wf_guard

identity nameonly '        run: git config user.name "release"'
expect 1 "a literal name that is not a bot account" wf_guard

identity twice '        run: git config user.email "bad@example.com" && git config user.email "41898282+github-actions[bot]@users.noreply.github.com"'
expect 1 "a bad email set before a good one on the same line" wf_guard

identity multikey_bad_email '        run: |
          git -c user.email=bad@example.com -c user.name="x[bot]" commit --amend --no-edit'
expect 1 "git -c with a bad email before a good name on one line" wf_guard

identity multikey_bad_name '        run: |
          git -c user.name="Someone" -c user.email=41898282+github-actions[bot]@users.noreply.github.com commit --amend --no-edit'
expect 1 "git -c with a bad name before a good email on one line" wf_guard

identity multikey_ok '        run: |
          git -c user.email=41898282+github-actions[bot]@users.noreply.github.com -c user.name="github-actions[bot]" commit --amend --no-edit'
expect 0 "git -c with a good email and name on one line" wf_guard

identity quoted_key_bad '        run: git -c "user.email=bad@example.com" commit --amend --no-edit'
expect 1 "git -c with the quote before the key and a bad email" wf_guard

identity comment_trailing '        run: |
          git config user.email "bad@example.com" # temp'
expect 1 "a bad email followed by a trailing comment" wf_guard

identity comment_line '        run: |
          # git config user.email "bad@example.com"'
expect 0 "a comment line is not a git identity" wf_guard

identity author_bad '        run: git commit --author="Someone <someone@example.com>" -m x'
expect 1 "--author with a human identity" wf_guard
identity author_ok '        run: git commit --author="github-actions[bot] <41898282+github-actions[bot]@users.noreply.github.com>" -m x'
expect 0 "--author with the linked bot identity" wf_guard

identity env_author_bad '        env:
          GIT_AUTHOR_NAME: Someone
          GIT_AUTHOR_EMAIL: bad@example.com'
expect 1 "GIT_AUTHOR_* in an env map with bad values" wf_guard
identity env_committer_ok '        env:
          GIT_COMMITTER_NAME: "github-actions[bot]"
          GIT_COMMITTER_EMAIL: 41898282+github-actions[bot]@users.noreply.github.com'
expect 0 "GIT_COMMITTER_* in an env map with the linked bot identity" wf_guard

identity inline_env_bad '        run: GIT_COMMITTER_NAME="github-actions[bot]" GIT_COMMITTER_EMAIL=bad@example.com git commit -m x'
expect 1 "GIT_COMMITTER_* set inline with a bad email after a good name" wf_guard
identity inline_env_ok '        run: GIT_AUTHOR_NAME="github-actions[bot]" GIT_AUTHOR_EMAIL=41898282+github-actions[bot]@users.noreply.github.com git commit -m x'
expect 0 "GIT_AUTHOR_* set inline with the linked bot identity" wf_guard

identity input_email_bad '      - uses: some/commit-action@v1
        with:
          commit_user_email: bad@example.com'
expect 1 "a commit_user_email action input with a bad value" wf_guard
identity input_names_ok '      - uses: some/commit-action@v1
        with:
          git-user-name: github-actions[bot]
          git-user-email: 41898282+github-actions[bot]@users.noreply.github.com'
expect 0 "git-user-name and git-user-email action inputs with the linked bot identity" wf_guard

identity input_committer_bad '      - uses: some/pr-action@v1
        with:
          committer: Someone <someone@example.com>'
expect 1 "a committer action input with a human identity" wf_guard
identity input_author_ok '      - uses: some/pr-action@v1
        with:
          author: github-actions[bot] <41898282+github-actions[bot]@users.noreply.github.com>'
expect 0 "an unquoted author action input with the linked bot identity" wf_guard

identity key_word '  authority-base:
    name: authority gate
      - uses: some/login-action@v1
        with:
          username: ${{ github.actor }}'
expect 0 "keys that only contain the words author or username are not identities" wf_guard

identity input_case '      - uses: some/commit-action@v1
        with:
          Commit_User_Email: 41898282+GITHUB-ACTIONS[BOT]@users.noreply.github.com'
expect 1 "a key matched without regard to case does not relax the value's own form" wf_guard

identity runtime "$token_step"'
      - run: |
          APP_BOT_ID=$(gh api "/users/${APP_SLUG}%5Bbot%5D" --jq .id)
          git -c user.name="${APP_SLUG}[bot]" \
            -c user.email="${APP_BOT_ID}+${APP_SLUG}[bot]@users.noreply.github.com" \
            commit --amend --no-edit
        env:
          APP_SLUG: ${{ steps.app-token.outputs.app-slug }}'
expect 0 "variables assigned from the token step's app-slug and an id lookup of it" wf_guard

identity runtime_expr "$token_step"'
      - id: bot
        run: |
          APP_BOT_ID=$(gh api "/users/${{ steps.app-token.outputs.app-slug }}%5Bbot%5D" --jq .id)
          echo "id=$APP_BOT_ID" >> "$GITHUB_OUTPUT"
      - uses: some/pr-action@v1
        with:
          committer: ${{ steps.app-token.outputs.app-slug }}[bot] <${{ steps.bot.outputs.id }}+${{ steps.app-token.outputs.app-slug }}[bot]@users.noreply.github.com>'
expect 0 "\${{ }} expressions of the token step's app-slug and a step output of the id lookup" wf_guard

identity runtime_expr_other_step "$token_step"'
      - id: other
        run: echo "slug=x" >> "$GITHUB_OUTPUT"
      - run: git config user.name "${{ steps.other.outputs.app-slug }}[bot]"'
expect 1 "an app-slug expression of a step that is not the token action" wf_guard

identity runtime_expr_unlooked "$token_step"'
      - id: bot
        run: echo "id=$SOMETHING" >> "$GITHUB_OUTPUT"
      - run: git config user.email "${{ steps.bot.outputs.id }}+${{ steps.app-token.outputs.app-slug }}[bot]@users.noreply.github.com"'
expect 1 "an id step output not written from an id lookup" wf_guard

identity runtime_no_token '      - run: |
          echo "${{ steps.app-token.outputs.app-slug }}"
          git -c user.name="${Y}[bot]" -c user.email="${X}+${Y}[bot]@users.noreply.github.com" commit --amend --no-edit'
expect 1 "arbitrary variables in a workflow with no token step" wf_guard

identity runtime_no_lookup "$token_step"'
      - run: git -c user.email="${X}+${APP_SLUG}[bot]@users.noreply.github.com" commit --amend --no-edit
        env:
          APP_SLUG: ${{ steps.app-token.outputs.app-slug }}'
expect 1 "an id that no gh api lookup assigned" wf_guard

identity runtime_foreign_slug "$token_step"'
      - run: |
          APP_BOT_ID=$(gh api "/users/${APP_SLUG}%5Bbot%5D" --jq .id)
          git -c user.email="${APP_BOT_ID}+${OTHER}[bot]@users.noreply.github.com" commit --amend --no-edit
        env:
          APP_SLUG: ${{ steps.app-token.outputs.app-slug }}'
expect 1 "a slug that is not the token action's output" wf_guard

identity runtime_mismatched_id "$token_step"'
      - id: other-token
        uses: actions/create-github-app-token@v3
      - run: |
          OTHER_ID=$(gh api "/users/${OTHER_SLUG}%5Bbot%5D" --jq .id)
          git -c user.email="${OTHER_ID}+${APP_SLUG}[bot]@users.noreply.github.com" commit --amend --no-edit
        env:
          APP_SLUG: ${{ steps.app-token.outputs.app-slug }}
          OTHER_SLUG: ${{ steps.other-token.outputs.app-slug }}'
expect 1 "an id looked up for one App's slug paired with another App's slug" wf_guard

identity runtime_no_prefix "$token_step"'
      - run: git config user.email "${APP_SLUG}[bot]@users.noreply.github.com"
        env:
          APP_SLUG: ${{ steps.app-token.outputs.app-slug }}'
expect 1 "the run-time form without the id prefix" wf_guard

identity none '      - run: echo no identity here'
expect 0 "a workflow that sets no identity" wf_guard

expect 1 "a missing workflow directory is not a clean one" \
  "$guard" "$fresh/.changeset" "$fresh/Cargo.toml" "v0.3.0" "$tmp/absent"

# The real workflows, so the guard cannot pass on fixtures while they regress.
repo_wf=$(cd "$(dirname "$guard")/../workflows" && pwd)
expect 0 "this repository's own workflows set only linked git identities" \
  "$guard" "$fresh/.changeset" "$fresh/Cargo.toml" "v0.3.0" "$repo_wf"

if [ "$fail" -eq 0 ]; then
  echo "release-invariants: all cases passed"
else
  echo "release-invariants: FAILURES"
fi
exit "$fail"
