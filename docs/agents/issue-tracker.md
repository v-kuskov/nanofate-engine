# Issue tracker: GitHub

Issues and specs live as GitHub issues on `v-kuskov/nanofate-engine`. Use the
`gh` CLI for every operation. `gh` is installed and authenticated as
`v-kuskov`.

## Conventions

- **Create an issue**: `gh issue create --title "..." --body "..."`. Use a
  heredoc for a multi-line body. The command prints the new issue URL.
- **Read an issue**: `gh issue view <number> --json number,title,body,labels,comments --jq '{number, title, body, labels: [.labels[].name], comments: [.comments[].body]}'`.
  Add `--comments` alone for the human-readable form.
- **List issues**:
  `gh issue list --state open --json number,title,body,labels --jq '[.[] | {number, title, body, labels: [.labels[].name]}]'`.
  Add `--label` and `--state` to filter.
- **Comment on an issue**: `gh issue comment <number> --body "..."`.
- **Apply or remove a label**: `gh issue edit <number> --add-label "..."` and
  `gh issue edit <number> --remove-label "..."`.
- **Close an issue**: `gh issue close <number> --comment "..."`.

`gh` reads the repository from `git remote -v`. Run it inside the clone and
omit `--repo`. Pass `--repo v-kuskov/nanofate-engine` in a script that runs
outside the clone.

## `--comments` and `--json` do not combine

`gh issue view` rejects the pair with `specify only one of --comments or --json`.
Use `--json ... --jq ...` to read the comments and the labels together. Use
`--comments` alone to read the issue as text.

## The repository is private

Only the owner reads and writes issues. There are no outside reporters. A
ticket that comes from a person other than the owner is unusual. Ask the owner
before you act on it.

## Pull requests as a triage surface

**PRs as a request surface: no.** _(Set to `yes` if this repository treats
external PRs as feature requests; `/triage` reads this flag.)_

When set to `yes`, PRs use the same labels and states as issues, through the
`gh pr` equivalents:

- **Read a PR**: `gh pr view <number> --comments`, and `gh pr diff <number>`
  for the diff.
- **List external PRs**: `gh pr list --state open --json number,title,body,labels,author,authorAssociation,comments`,
  then keep only `authorAssociation` of `CONTRIBUTOR`, `FIRST_TIME_CONTRIBUTOR`
  or `NONE`.
- **Comment, label, close**: `gh pr comment`, `gh pr edit --add-label` or
  `--remove-label`, `gh pr close`.

GitHub shares one number space across issues and PRs. A bare `#42` can be
either. Resolve it with `gh pr view 42` and fall back to `gh issue view 42`.

## When a skill says "publish to the issue tracker"

Create a GitHub issue with `gh issue create`. Report the issue number and URL.

## When a skill says "fetch the relevant ticket"

Run `gh issue view <number> --json number,title,body,labels,comments` and read
the result. The user normally passes the number or the URL.

## Wayfinding operations

Used by `/wayfinder`. The **map** is a single issue with **child** issues as
tickets.

- **Map**: one issue labelled `wayfinder:map` that holds the Notes,
  Decisions-so-far and Fog body. `gh issue create --label wayfinder:map`.
- **Child ticket**: an issue linked to the map as a GitHub sub-issue, through
  `gh api` on the sub-issues endpoint. Where sub-issues are not enabled, add the
  child to a task list in the map body and put `Part of #<map>` at the top of
  the child body. Labels: `wayfinder:<type>` (`research`, `prototype`,
  `grilling`, `task`). Once claimed, the ticket is assigned to the driving dev.
- **Blocking**: GitHub native issue dependencies. Add an edge with
  `gh api --method POST repos/<owner>/<repo>/issues/<child>/dependencies/blocked_by -F issue_id=<blocker-db-id>`,
  where `<blocker-db-id>` is the numeric database id of the blocker
  (`gh api repos/<owner>/<repo>/issues/<n> --jq .id`), not the `#number` or the
  `node_id`. GitHub reports `issue_dependencies_summary.blocked_by`: the open
  blockers, which are the live gate. Where dependencies are not available, put a
  `Blocked by: #<n>, #<n>` line at the top of the child body. A ticket is
  unblocked when every blocker is closed.
- **Frontier query**: list the open children of the map, drop every child that
  has an open blocker (`issue_dependencies_summary.blocked_by > 0`, or an open
  issue in the `Blocked by` line) or an assignee. The first child in map order
  wins.
- **Claim**: `gh issue edit <n> --add-assignee @me`. This is the first write of
  the session.
- **Resolve**: `gh issue comment <n> --body "<answer>"`, then
  `gh issue close <n>`, then append a context pointer to the Decisions-so-far
  section of the map.
