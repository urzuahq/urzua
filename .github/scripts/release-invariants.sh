#!/usr/bin/env bash
# Three facts about a release that nothing else checks.
#
# usage: release-invariants.sh [changeset-dir] [manifest] [newest-tag] [workflows-dir]
#
# The first two defects this guards against shipped in one evening (BUG-92, and the
# changeset level below), and both had the same single symptom: the release
# PR's title changing quietly. A title changing on an already-open PR is not
# something anyone re-reads, so it went unnoticed twice.
#
# Extracted from the workflow so it can be exercised, matching release-guard.sh.
set -uo pipefail

changeset_dir="${1:-.changeset}"
manifest="${2:-rust/Cargo.toml}"
latest_tag="${3:-}"
workflows_dir="${4:-.github/workflows}"

fail=0

# 1. A release-prep version bump must not reach main ahead of its tag.
#
# With fragments pending, nothing has been released since the last tag, so the
# manifest must still carry that tag's version. BUG-92 reached main because a
# bugfix branch was cut from `release` and carried its prep commit: the
# manifest said 0.4.0 while the newest tag was v0.3.0, and knope then computed
# every subsequent release from a version that was never published.
#
# Only checked while fragments are pending. `publish-release` merges to main
# before `knope release` tags, so a legitimate window exists where the manifest
# leads the tag -- and that window always has an empty changeset directory.
pending=$(find "$changeset_dir" -maxdepth 1 -name '*.md' 2>/dev/null | wc -l | tr -d ' ')
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$manifest" | head -1)

if [ "$pending" -gt 0 ]; then
  if [ -z "$latest_tag" ]; then
    # "I could not determine the newest tag" is not "the versions agree" --
    # the distinction doctor's ci-wired check got right this same release.
    echo "::error::could not determine the newest tag (shallow checkout, or no tags) -- cannot compare $manifest's version against it"
    fail=1
  elif [ "v$version" != "$latest_tag" ]; then
    echo "::error::$manifest says $version but the newest tag is $latest_tag, with $pending changeset fragment(s) still pending -- a release-prep bump has reached this branch ahead of its release (BUG-92)"
    fail=1
  fi
fi

# 2. A fragment describing a breaking change must declare `major`.
#
# Pre-1.0, knope maps major to a minor bump and minor to a patch bump. So
# `minor` on a breaking change ships it as a patch, and the generated CHANGELOG
# carries no Breaking Changes section -- an adopter upgrading a patch gets a
# config that does not load, with nothing in the release notes saying so.
for fragment in "$changeset_dir"/*.md; do
  [ -e "$fragment" ] || continue
  # By key, inside the frontmatter block: a fragment that lists `closes` before
  # `default` declares its level just the same, and reading only line 2 took
  # that for "no level" and skipped the check without a word.
  level=$(awk '
    NR == 1 { if ($0 != "---") exit; next }
    $0 == "---" { exit }
    /^default:[ \t]*/ { sub(/^default:[ \t]*/, ""); sub(/[ \t]+$/, ""); print; exit }
  ' "$fragment")
  [ -n "$level" ] || continue
  [ "$level" = "major" ] && continue
  # A *declaration*, not a mention: `**Breaking: ...` or `Breaking: ...` at the
  # start of a line, which is how a breaking fragment is actually written. A
  # bare keyword match fires on prose *about* breaking changes -- it did, on
  # this guard's own changeset, which is the same wrong-in-both-directions
  # failure `claim.status-agreement` documents for its closing verbs.
  if grep -qE '^\*{0,2}Breaking[:*]' "$fragment"; then
    echo "::error::$fragment declares '$level' but its text describes a breaking change -- pre-1.0 that ships as a $( [ "$level" = "minor" ] && echo patch || echo "$level" ) release with no Breaking Changes section"
    fail=1
  fi
done

# 3. A git identity a workflow sets must belong to a GitHub account.
#
# The release PR's commit was authored urzua-release-bot@users.noreply.github.com,
# an address no account owns, so main's ruleset held every release PR for an
# extra approval of unattributed changes. A bot's noreply address links to its
# account only with the numeric id prefix: <id>+<name>[bot]@users.noreply.github.com.
#
# A literal identity must have that form. Otherwise the slug must come from the
# app-slug output of an actions/create-github-app-token step, as that output
# expression or a variable assigned from it, and the id from a
# `gh api "/users/<slug>%5Bbot%5D" ... .id` lookup of that same slug, as the
# variable it assigns or a step output written from that variable.
#
# Every channel that sets an identity is read, every occurrence on a line:
# user.name/user.email (git config, git -c), --author, GIT_AUTHOR_*/GIT_COMMITTER_*
# (env maps and inline), and action inputs whose key names a user name or email,
# an author or a committer.
if [ ! -d "$workflows_dir" ]; then
  echo "::error::no workflow directory at $workflows_dir -- cannot check the git identities it sets"
  fail=1
fi

noreply='@users\.noreply\.github\.com'
literal_email='^[0-9]+\+[A-Za-z0-9._-]+\[bot\]'"$noreply"'$'
literal_name='^[A-Za-z0-9._-]+\[bot\]$'
var_ref='^\$\{?([A-Za-z_][A-Za-z0-9_]*)\}?$'
step_output='^\$\{\{steps\.([A-Za-z0-9_-]+)\.outputs\.([A-Za-z0-9_-]+)\}\}$'
author_form='^(.*[^[:space:]])[[:space:]]*<([^>]*)>$'
occurrence='(user\.(name|email)[[:space:]=]+|GIT_(AUTHOR|COMMITTER)_(NAME|EMAIL)[[:space:]]*[:=][[:space:]]*|--author[[:space:]=][[:space:]]*)'
yaml_key='^[[:space:]]*(-[[:space:]]+)?([A-Za-z0-9_-]+):[[:space:]]*(.*)$'
# Whole words of the key, so `authority-base` is not an author and a registry
# login's `username` is not a git user name.
identity_key='(^|[-_])(author|committer|user[-_](name|email))([-_]|$)'

# Space-separated `key=value` sets, rebuilt per workflow.
token_steps=" " slug_vars=" " id_vars=" " id_outputs=" "

lookup() { # lookup <set> <key>: sets $found to the key's value
  local entry
  for entry in $1; do
    [ "${entry%%=*}" = "$2" ] && { found=${entry#*=}; return 0; }
  done
  return 1
}

slug_key() { # sets $key to the token step whose app-slug $1 names
  if [[ $1 =~ $var_ref ]]; then
    lookup "$slug_vars" "${BASH_REMATCH[1]}" && key=$found
  elif [[ $1 =~ $step_output ]] && [ "${BASH_REMATCH[2]}" = app-slug ]; then
    lookup "$token_steps" "${BASH_REMATCH[1]}" && key=${BASH_REMATCH[1]}
  else
    return 1
  fi
}

id_key() { # sets $key to the token step whose bot id $1 holds
  if [[ $1 =~ $var_ref ]]; then
    lookup "$id_vars" "${BASH_REMATCH[1]}" && key=$found
  elif [[ $1 =~ $step_output ]]; then
    lookup "$id_outputs" "${BASH_REMATCH[1]}.${BASH_REMATCH[2]}" && key=$found
  else
    return 1
  fi
}

check_name() {
  [[ $1 =~ $literal_name ]] && return 0
  [[ $1 == *'[bot]' ]] && slug_key "${1%\[bot\]}"
}

check_email() {
  [[ $1 =~ $literal_email ]] && return 0
  [[ $1 =~ ^([^+]+)\+(.+)\[bot\]$noreply$ ]] || return 1
  local id=${BASH_REMATCH[1]} slug=${BASH_REMATCH[2]} id_of slug_of
  id_key "$id" && id_of=$key || return 1
  slug_key "$slug" && slug_of=$key || return 1
  [ "$id_of" = "$slug_of" ]
}

check_author() {
  [[ $1 =~ $author_form ]] || return 1
  local email=${BASH_REMATCH[2]}
  check_name "${BASH_REMATCH[1]}" && check_email "$email"
}

# Sets $value to the shell word at the start of $1: the quoted text, or the
# unquoted text up to whitespace, a quote or a shell operator.
shell_value() {
  local r=$1
  if [[ $r == \"* ]]; then r=${r#\"}; value=${r%%\"*}
  elif [[ $r == \'* ]]; then r=${r#\'}; value=${r%%\'*}
  else value=${r%%[[:space:]\"\'\\;\&\|\)]*}
  fi
}

# Sets $value to the YAML scalar $1: the quoted text, or the rest of the line
# without a trailing comment.
yaml_value() {
  local r=$1
  if [[ $r == \"* || $r == \'* ]]; then shell_value "$r"; return; fi
  r=${r%%[[:space:]]#*}
  value=${r%"${r##*[![:space:]]}"}
}

check_identity() { # check_identity <label> <name|email|author>
  local ok=1
  identities=$((identities + 1))
  case $2 in
    name) check_name "$value" && ok=0 ;;
    email) check_email "$value" && ok=0 ;;
    *) check_author "$value" && ok=0 ;;
  esac
  if [ "$ok" -ne 0 ]; then
    echo "::error file=$wf,line=$lineno::git identity $1 '$value' is not linked to a GitHub account: use <id>+<name>[bot]@users.noreply.github.com, or build it from a create-github-app-token step's app-slug output and a gh api id lookup of that slug"
    fail=1
  fi
}

end_step() {
  [ "$step_token" -eq 1 ] && [ -n "$step_id" ] && token_steps+="$step_id=1 "
  step_id="" step_token=0
}

identities=0
workflows=0
norm=$(mktemp)
trap 'rm -f "$norm"' EXIT
for wf in "$workflows_dir"/*.yml "$workflows_dir"/*.yaml; do
  [ -e "$wf" ] || continue
  workflows=$((workflows + 1))
  # `${{ steps.x.outputs.y }}` -> `${{steps.x.outputs.y}}`, so an expression is one word.
  sed -E 's/\$\{\{[[:space:]]*([^[:space:]}]+)[[:space:]]*\}\}/${{\1}}/g' "$wf" > "$norm"

  token_steps=" " slug_vars=" " id_vars=" " id_outputs=" " step_ids=" "
  # A step starts at `- `; its id and uses may come in either order.
  step=0 step_id="" step_token=0
  while IFS= read -r text; do
    if [[ $text =~ ^[[:space:]]*-[[:space:]] ]]; then end_step; step=$((step + 1)); fi
    [[ $text =~ ^[[:space:]]*(-[[:space:]]+)?id:[[:space:]]*[\"\']?([A-Za-z0-9_-]+) ]] && { step_id=${BASH_REMATCH[2]}; step_ids+="$step=$step_id "; }
    [[ $text =~ ^[[:space:]]*(-[[:space:]]+)?uses:[[:space:]]*actions/create-github-app-token@ ]] && step_token=1
  done < "$norm"
  end_step

  # Slug variables, then id lookups of them, then id step outputs: each needs the one before.
  while IFS= read -r text; do
    if [[ $text =~ ^[[:space:]]*(export[[:space:]]+)?([A-Za-z_][A-Za-z0-9_]*)(:[[:space:]]*|=)[\"\']?(\$\{\{[^}]*\}\})[\"\']?[[:space:]]*$ ]]; then
      name=${BASH_REMATCH[2]}
      if slug_key "${BASH_REMATCH[4]}"; then slug_vars+="$name=$key "; fi
    fi
  done < "$norm"
  while IFS= read -r text; do
    if [[ $text =~ ^[[:space:]]*([A-Za-z_][A-Za-z0-9_]*)=\$\(gh[[:space:]]+api[[:space:]]+\"/users/([^\"%]+)%5Bbot%5D\"[[:space:]].*\.id\)[[:space:]]*$ ]]; then
      name=${BASH_REMATCH[1]}
      slug_key "${BASH_REMATCH[2]}" && id_vars+="$name=$key "
    fi
  done < "$norm"
  step=0
  while IFS= read -r text; do
    [[ $text =~ ^[[:space:]]*-[[:space:]] ]] && step=$((step + 1))
    if [[ $text =~ echo[[:space:]]+[\"\']?([A-Za-z0-9_-]+)=(\$\{?[A-Za-z_][A-Za-z0-9_]*\}?)[\"\']?[[:space:]]*\>\>[[:space:]]*\"?\$\{?GITHUB_OUTPUT\}?\"? ]]; then
      out=${BASH_REMATCH[1]}
      ref=${BASH_REMATCH[2]}
      if lookup "$step_ids" "$step"; then
        owner=$found
        id_key "$ref" && id_outputs+="$owner.$out=$key "
      fi
    fi
  done < "$norm"

  lineno=0
  while IFS= read -r text; do
    lineno=$((lineno + 1))
    trimmed=${text#"${text%%[![:space:]]*}"}
    [[ $trimmed == '#'* ]] && continue

    rest=$text
    while [[ $rest =~ $occurrence ]]; do
      m=${BASH_REMATCH[0]}
      rest=${rest#*"$m"}
      if [[ $m == GIT_*:* ]]; then yaml_value "$rest"; else shell_value "$rest"; fi
      case $m in
        user.name*) check_identity user.name name ;;
        user.email*) check_identity user.email email ;;
        GIT_*_NAME*) check_identity "${m%%[[:space:]:=]*}" name ;;
        GIT_*_EMAIL*) check_identity "${m%%[[:space:]:=]*}" email ;;
        *) check_identity --author author ;;
      esac
    done

    if [[ $text =~ $yaml_key ]]; then
      key_name=${BASH_REMATCH[2]}
      yaml_value "${BASH_REMATCH[3]}"
      kind=""
      shopt -s nocasematch
      if [[ $key_name =~ $identity_key ]]; then
        case $key_name in
          GIT_AUTHOR_*|GIT_COMMITTER_*) ;;
          *email*) kind=email ;;
          *name*) kind=name ;;
          *) kind=author ;;
        esac
      fi
      shopt -u nocasematch
      [ -n "$kind" ] && check_identity "$key_name" "$kind"
    fi
  done < "$norm"
done

[ "$fail" -eq 0 ] && echo "::notice::release invariants hold: manifest $version, newest tag ${latest_tag:-none}, $pending fragment(s) pending, $identities git identit(ies) in $workflows workflow(s) linked to an account"
exit "$fail"
