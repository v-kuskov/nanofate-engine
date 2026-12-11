# Triage Labels

The skills speak in terms of canonical triage roles. This file maps those roles
to the label strings used in the `v-kuskov/nanofate-engine` GitHub repository.

## State roles

A ticket holds exactly one state label.

| Role | Label in the tracker | Meaning |
| ---- | -------------------- | ------- |
| `needs-triage` | `needs-triage` | The maintainer must evaluate the ticket. |
| `needs-info` | `needs-info` | The ticket waits for the reporter. |
| `ready-for-agent` | `ready-for-agent` | Fully specified. An agent can do the work without a human. |
| `ready-for-human` | `ready-for-human` | A human must do the work. |
| `wontfix` | `wontfix` | The project will not do the work. |

## Category roles

A ticket holds exactly one category label.

| Role | Label in the tracker | Meaning |
| ---- | -------------------- | ------- |
| `bug` | `bug` | Something is broken. |
| `enhancement` | `enhancement` | A new feature or an improvement. |

The role name and the label string are the same. Use the label string as it is
written here.

## The labels exist already

The repository holds all seven labels. Run `gh label list` to see them. A skill
does not create them. If a label is missing, create it one time:

```sh
gh label create <name> --color <#rrggbb> --description "<meaning>"
```

The color and the description are optional. The name is not.

## Apply a label

```sh
gh issue edit <number> --add-label needs-triage
gh issue edit <number> --remove-label needs-triage
```

Pass `--add-label` and `--remove-label` in one command to replace a label:

```sh
gh issue edit <number> --remove-label needs-triage --add-label ready-for-agent
```

If two state labels conflict, stop and ask the maintainer.

## State transitions

A ticket with no state label goes to `needs-triage` first. From there it moves
to `needs-info`, `ready-for-agent`, `ready-for-human` or `wontfix`.
`needs-info` returns to `needs-triage` when the reporter answers. The
maintainer can override a transition at any time.

## Pull requests are not triaged

The repository is private and holds one maintainer, so no external PR arrives.
`/triage` triages issues only. See the flag in `docs/agents/issue-tracker.md`
before you change this.

## When a skill says "apply the AFK-ready label"

Use `ready-for-agent`. "AFK" means the agent works without a human present.
