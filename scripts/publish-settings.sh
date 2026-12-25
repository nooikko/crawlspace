#!/bin/sh
# Repository settings that GitHub only allows once the repository is public.
# Run once, right after making it public. Needs gh, signed in as an admin.
set -eu
repo=nooikko/crawlspace

[ "$(gh repo view "$repo" --json visibility --jq .visibility)" = PUBLIC ] || {
  echo "$repo isn't public yet" >&2
  exit 1
}

gh repo edit "$repo" --enable-secret-scanning --enable-secret-scanning-push-protection
gh api --silent --method PUT "repos/$repo/private-vulnerability-reporting"

# Admins may bypass the review: a sole maintainer can't approve their own pull request.
gh api --silent --method POST "repos/$repo/rulesets" --input - <<'JSON'
{
  "name": "main",
  "target": "branch",
  "enforcement": "active",
  "bypass_actors": [{ "actor_id": 5, "actor_type": "RepositoryRole", "bypass_mode": "pull_request" }],
  "conditions": { "ref_name": { "include": ["~DEFAULT_BRANCH"], "exclude": [] } },
  "rules": [
    { "type": "deletion" },
    { "type": "non_fast_forward" },
    {
      "type": "pull_request",
      "parameters": {
        "required_approving_review_count": 1,
        "require_code_owner_review": true,
        "dismiss_stale_reviews_on_push": true,
        "require_last_push_approval": false,
        "required_review_thread_resolution": false
      }
    },
    {
      "type": "required_status_checks",
      "parameters": {
        "strict_required_status_checks_policy": false,
        "required_status_checks": [
          { "context": "frontend" },
          { "context": "rust (Apple silicon)" },
          { "context": "rust (Intel)" },
          { "context": "dependencies" }
        ]
      }
    }
  ]
}
JSON
gh ruleset check main --repo "$repo"
