---
name: release
description: Cut a new version of Crawlspace - bump the version, check it, tag it and watch the release build.
argument-hint: "[version, or major|minor|patch]"
disable-model-invocation: true
---

# Release

Cut a release by following `docs/releasing.md`.

1. Stop if the working tree isn't clean, or `main` isn't level with `origin/main`,
   or CI on that commit isn't green.
2. Read the commits since the last tag. If no version was given, pick the bump from
   what changed for users, and say why.
3. Make the version change on a branch and open its pull request. Don't merge it:
   wait for the owner.
4. Once it's merged, show the exact tag command and get a yes before pushing the
   tag. Pushing it publishes the release.
5. Watch the run with `gh run watch`. When it's done, download the .dmg from the
   release, compare it with `SHA256SUMS`, and report the link and whether the build
   was notarized.

If the build fails, fix it on `main` and cut a new patch version. Never move a tag
that has been pushed.
