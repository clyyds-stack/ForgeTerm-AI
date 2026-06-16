# Domain Docs

Engineering skills should use this repo's domain documentation before making broad changes.

## Before Exploring, Read These

- `CONTEXT.md` at the repository root.
- Relevant ADRs under `docs/adr/`, if any exist.

If these documents are incomplete, continue quietly and infer from the code. Producer skills such as `grill-with-docs` can expand the docs when terms or decisions are clarified.

## File Structure

This is a single-context repo:

```text
/
|-- CONTEXT.md
|-- docs/
|   |-- adr/
|   `-- agents/
`-- src/
```

## Use the Glossary's Vocabulary

When naming issues, refactor proposals, hypotheses, or tests, prefer terms already defined in `CONTEXT.md`.

If a needed concept is missing from the glossary, treat that as a signal to either avoid inventing new language or capture the gap for a future documentation pass.

## Flag ADR Conflicts

If a proposed change conflicts with an existing ADR, call out the conflict explicitly instead of silently overriding the prior decision.
