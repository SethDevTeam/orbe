# Changelog fragments

One file per user-visible change, so a release note never has to be reconstructed from commits.

**Convention:** `changelog/unreleased/<slug>.md`, one file per change:

```markdown
### Added
- Assistant queues every task as a `br` issue (audit trail).
```

Sections follow Keep a Changelog: `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed`,
`Security`. Keep each entry to one line a shop owner could understand.

**Release flow:** `just changelog` regenerates `CHANGELOG.md` from commits with git-cliff;
fragments that are still unreleased are appended by hand into the `Unreleased` section.
At release time the fragments are folded into the version section and deleted.
