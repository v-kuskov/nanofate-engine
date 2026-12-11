# Domain docs

How the engineering skills consume this repo's domain documentation.

## Before exploring, read these

- **`GLOSSARY-MAP.md`** at the repo root. It lists every context and points at
  one `GLOSSARY.md` per context. Read the glossaries for the contexts you touch.
- **`docs/adr/`** at the repo root. Read the ADRs that touch your area.

If a file does not exist, proceed silently. Do not flag it. The `domain-modeling`
skill creates these lazily when a term or a decision is resolved.

## Layout

This is a multi-context repo. Contexts live in `crates/`:

```
/
├── GLOSSARY-MAP.md              ← context index + relationships
├── docs/adr/                    ← every ADR, no other location
│   └── 0001-descriptor-sets.md
└── crates/
    ├── backend/
    │   └── GLOSSARY.md
    ├── containers/
    │   └── GLOSSARY.md
    └── ...
```

Current contexts: `assets`, `assets-pipeline`, `async`, `backend`, `containers`,
`vfs`. Each one is a crate directory under `crates/` that holds a `GLOSSARY.md`.
`GLOSSARY-MAP.md` is the authority; when a context is added or removed, update both.

ADRs live in `docs/adr/` only. Do not create `docs/adr/` inside a crate or a
context directory. An ADR that concerns one context is still written at the repo
root, and it names the context in its title.

## Use the glossary's vocabulary

When your output names a domain concept — a ticket subject, a refactor proposal, a
hypothesis, a test name — use the term as the glossary defines it. Do not drift to
synonyms the glossary avoids.

A missing term is a signal: either you are inventing language the project does not
use, or there is a real gap to record with the `domain-modeling` skill.

## Flag ADR conflicts

If your output contradicts an ADR, surface it instead of silently overriding it:

> _Contradicts ADR-0001 (descriptor sets), but worth reopening because…_
