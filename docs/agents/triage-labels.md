# Triage Labels

The skills speak in terms of canonical triage roles. This file maps those roles to
the label strings used in the `vkengine` tracker on todo.sr.ht.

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

## Labels are tracker objects

A label belongs to the tracker, not to a ticket. Create the label one time, then
attach it to many tickets:

```sh
hut todo label create -t vkengine <name> -b <#rrggbb>
hut todo ticket label -t vkengine <ID> -l <name>
```

A label that does not exist in the tracker aborts the attach step. Run
`hut todo label list -t vkengine` to see the labels that exist.

## Replace a label

Remove the old label before you add the new one:

```sh
hut todo ticket unlabel -t vkengine <ID> -l needs-triage
hut todo ticket label -t vkengine <ID> -l ready-for-agent
```

If two state labels conflict, stop and ask the maintainer.

## State transitions

A ticket with no state label goes to `needs-triage` first. From there it moves to
`needs-info`, `ready-for-agent`, `ready-for-human`, or `wontfix`. `needs-info`
returns to `needs-triage` when the reporter answers. The maintainer can override a
transition at any time.

## Pull requests are not triaged

Patches arrive on the project mailing list. This tracker holds no pull requests,
so the pull-request part of the triage procedure does not apply.

## When a skill says "apply the AFK-ready label"

Use `ready-for-agent`. "AFK" means the agent works without a human present.
