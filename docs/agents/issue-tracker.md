# Issue tracker: SourceHut

Tickets live in the `vkengine` tracker on todo.sr.ht:
https://todo.sr.ht/~gigablaster/vkengine

Use the `hut` CLI. It is installed and authenticated as `~gigablaster`.

## A ticket has no headers

`hut todo ticket create` does not read an email. It does not parse `Subject:`,
`Labels:`, `From:`, or any `Key: value` line. The input is:

```
<subject on line 1>
<blank line>
<markdown description from line 3 on>
```

- Line 1 is the subject. hut trims it.
- Every line after line 1 is the body. Line 2 is usually blank.
- An empty line 1 aborts the ticket.

Do not write headers. Do not imitate email. `Subject: Fix the leak` produces a
ticket titled `Subject: Fix the leak`.

## Create a ticket

Write the file, then pipe it:

```sh
hut todo ticket create -t vkengine --stdin < .scratch/ticket.txt
```

`--stdin` is the default in hut 0.8; keep it explicit in scripts. `--stdin=false`
opens `$EDITOR`. hut prints a `Subject:` prompt and a `Description` prompt even in
stdin mode. Ignore them. The ticket ID is on the `Created new ticket #<ID>` line.

## Select the tracker

`-t vkengine` names the tracker. Inside this repo hut guesses the tracker from
the git remote, so `-t` is optional there. Pass `-t vkengine` in scripts and in
any other directory.

## Read tickets

```sh
hut todo ticket list -t vkengine
hut todo ticket list -t vkengine -s IN_PROGRESS
hut todo ticket show -t vkengine <ID>
```

Statuses: `REPORTED`, `CONFIRMED`, `IN_PROGRESS`, `PENDING`, `RESOLVED`.

`show` prints a broken link, `https://todo.sr.ht//vkengine/<ID>`, with the owner
missing. Do not copy it. The real URL is
`https://todo.sr.ht/~gigablaster/vkengine/<ID>`.

## Close a ticket

```sh
hut todo ticket delete -t vkengine <ID> --yes
```

`delete` asks for confirmation unless you pass `-y`/`--yes`.

## Comment on a ticket

```sh
hut todo ticket comment -t vkengine <ID> --stdin < .scratch/note.md
```

`--stdin` is the default. A comment is all body: the first line is not a subject.
A comment can move the ticket in one step:

```sh
hut todo ticket comment -t vkengine <ID> -s RESOLVED -r FIXED --stdin < .scratch/note.md
```

`-r` requires `-s RESOLVED`, and `-s RESOLVED` requires `-r`.
Resolutions: `UNRESOLVED`, `CLOSED`, `FIXED`, `IMPLEMENTED`, `WONT_FIX`,
`BY_DESIGN`, `INVALID`, `DUPLICATE`, `NOT_OUR_BUG`.

## Change status without a comment

```sh
hut todo ticket update-status -t vkengine <ID> -s IN_PROGRESS
hut todo ticket update-status -t vkengine <ID> -s RESOLVED -r IMPLEMENTED
```

## Labels

A label is a tracker object, not a ticket field. Creating a ticket cannot set
labels. Create the label first, then attach it:

```sh
hut todo label create -t vkengine <name> -b <#rrggbb>
hut todo label list -t vkengine
hut todo ticket label -t vkengine <ID> -l <name>
hut todo ticket unlabel -t vkengine <ID> -l <name>
```

## Edit a ticket

```sh
hut todo ticket edit -t vkengine <ID>
```

`edit` has no `--stdin`. It opens `$EDITOR` on a file that holds the subject on
line 1, a blank line, then the body. With no human present, point `$EDITOR` at a
script that overwrites that file.

## When a skill says "publish to the issue tracker"

Write a ticket file: subject on line 1, blank line, markdown body. Run
`hut todo ticket create -t vkengine --stdin < <file>`. Report the ticket ID and
`https://todo.sr.ht/~gigablaster/vkengine/<ID>`.

## When a skill says "fetch the relevant ticket"

Run `hut todo ticket show -t vkengine <ID>`. The user normally passes the ID or
the URL.

## Patches are not tickets

Contributors send patches to the project mailing list. The tracker is not a
request surface. Do not wait for external pull requests.
