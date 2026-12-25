#!/bin/sh
# Repository settings that GitHub only allows once the repository is public.
# Run once, right after making it public. Needs gh, signed in as an admin.
set -eu
repo=nooikko/crawlspace

[ "$(gh repo view "$repo" --json visibility --jq .visibility)" = PUBLIC ] || {
  echo "$repo isn't public yet" >&2
  exit 1
}

gh repo edit "$repo" --enable-secret-scanning --enable-secret-scanning-push-protection --enable-discussions
gh api --silent --method PUT "repos/$repo/private-vulnerability-reporting"
gh api --silent --method PUT "repos/$repo/vulnerability-alerts"
gh api --silent --method PUT "repos/$repo/automated-security-fixes"

# No review is required: a sole maintainer can't approve their own pull request.
# 15368 is GitHub Actions, so no other app can report these checks as passed.
gh api --silent --method POST "repos/$repo/rulesets" --input - <<'JSON'
{
  "name": "main",
  "target": "branch",
  "enforcement": "active",
  "bypass_actors": [{ "actor_id": 5, "actor_type": "RepositoryRole", "bypass_mode": "always" }],
  "conditions": { "ref_name": { "include": ["~DEFAULT_BRANCH"], "exclude": [] } },
  "rules": [
    { "type": "deletion" },
    { "type": "non_fast_forward" },
    {
      "type": "pull_request",
      "parameters": {
        "required_approving_review_count": 0,
        "require_code_owner_review": false,
        "dismiss_stale_reviews_on_push": false,
        "require_last_push_approval": false,
        "require_extra_approval_for_unattributed_changes": false,
        "required_review_thread_resolution": false
      }
    },
    {
      "type": "required_status_checks",
      "parameters": {
        "strict_required_status_checks_policy": false,
        "required_status_checks": [
          { "context": "frontend", "integration_id": 15368 },
          { "context": "rust (Apple silicon)", "integration_id": 15368 },
          { "context": "rust (Intel)", "integration_id": 15368 },
          { "context": "dependencies", "integration_id": 15368 }
        ]
      }
    }
  ]
}
JSON
gh ruleset check main --repo "$repo"
