# Prefer Worktrees

Work that changes files happens in a git worktree. Take it from creation to merge
to cleanup without being asked.

## Default to a worktree

Use `EnterWorktree` at the start of any task that will modify files. That tool is
gated — it fires only when the user or project instructions call for a worktree.
This rule is that instruction.

Worktrees live inside the repository, under `.claude/worktrees/`, on their own
branch. Never create one beside the repository (`../<repo>-<name>`) or anywhere
else outside it. `EnterWorktree` and `isolation: worktree` put it there. From a
shell, use `~/.claude/hooks/agent-worktree new <name>` where the worktree kit is
installed, and `git worktree add .claude/worktrees/<name>` where it is not.

Check what the worktree started from. Claude Code's default is
`origin/<default-branch>` unless `worktree.baseRef` is set to `head`. The
worktree kit starts from the current `HEAD`. Work that is not pushed yet is
only in the second.

Subagents that modify files in parallel get `isolation: worktree`, so their edits
cannot collide.

Skip the worktree only when:

- The project is not a git repository.
- The work changes nothing: questions, review, exploration.
- The session is already in a worktree.

## Set up what the task needs

A worktree is a fresh checkout. It has no gitignored files and no installed
dependencies. Identify the commands the task needs, then prepare their
prerequisites before running them.

- Bring in only the gitignored files those commands need — `.env`, local config —
  from the main checkout. The worktree kit copies these when it creates the
  worktree. Never copy dependency or build folders such as `node_modules`,
  `target` or `dist`. Follow the project's setup instructions. If a required
  file is undocumented, establish the need from the project and add it to the
  setup instructions, or to `.worktreeinclude`, which the kit and Claude Code
  both read, so the next worktree does not rediscover it.
- Install the dependencies needed for those commands inside the worktree.

A prose edit does not need runtime configuration or application dependencies
unless its required checks use them. Preparation follows the work being done.

## Finish the cycle

Create, set up, work, commit, rebase, verify, merge, remove. One autonomous unit.

Do not stop to ask whether to merge. Do not leave a finished worktree on disk. Do
not hand back a branch for someone else to integrate.

## Merging

1. Commit the work in the worktree.
2. Fetch the target branch.
3. Rebase the worktree branch onto it.
4. Resolve conflicts **in the worktree**. Never resolve them on the target
   branch.
5. Verify in the worktree after the rebase. Run the project's required checks and
   checks relevant to the change: builds and tests for affected code, text and
   link checks for prose. Do not add an application build to a prose-only task
   unless the project requires it.
6. Review the diff against the target.
7. Merge. After the rebase this is a fast-forward.
8. Remove the worktree.

The target is the branch the worktree was created from, usually `main`.

Do not push. Merging locally ends the cycle. Publishing is a separate request.

Rebasing first is what keeps parallel agents out of each other's way. Conflict
resolution stays isolated, and the merge itself is a fast-forward with no window
to contend over.

## When other agents are working

Check before merging. `git worktree list` shows the other active worktrees.

If the target branch moved while you were working, repeat steps 2 through 7 —
fetch, rebase, verify, merge — so you land on top of what they merged. If it
moved again, do it again.

Waiting is not asking. Never stop and ask permission to merge because other
agents are running. Serialize, then continue.

## Cleanup

Remove the worktree once the work is merged — `git worktree remove <path>`, then
`git branch -d <task-branch>`. Removing a merged worktree is the last step of the
cycle, not a separate decision to raise.

A worktree holding uncommitted or untracked files refuses to be removed without
`--force`. That refusal means work was left behind — find out what it is before
discarding it.

Where the worktree kit is installed, a background sweep also removes worktrees
that are clean and landed. It is a backstop, not the cleanup step. Elsewhere
nothing sweeps them: `git worktree prune` only drops entries whose directories
are already gone.
