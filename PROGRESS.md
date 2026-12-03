# Ember · Progress

The plan, as a tree: phases, areas, items (one piece of work one agent finishes in one session) and details (what an item must have, each ticked on its own). `ws progress` checks it and draws it; `ws progress --next` lists what can start now.

This item came from Tandem's plan when Tandem was split into Shell and Ember (2026-12-03), with its id; the work before it (threads, chat, status, usage) was done before Tandem kept a plan. The split itself is an item of Shell's plan.

**Now:** nothing started; Ember's checks wait on Nez (VERIFY.md).

## Format (ws progress reads this)

- `# N · name` is a phase, followed by one line of what it means.
- `## N.M · name` is an area; the line under it starting `?` is its question; `> tags: ...` its tags.
- `### [ ] N.M.K · name` is an item (`[x]` done, `[~]` started). The `> ` line under it is its data: `id`, `from`, `needs` (ids), `size` (S, M, L), `tags`, `test`, `see`, separated by ` | `.
- `- [ ] N.M.K.D · text #tag` is a detail; an indented `- [ ]` is a sub-detail; a plain `- ` bullet is a note.
- A new item gets the next free id (`ws progress --next-id`); ids never change, display numbers may (`ws progress --renumber`).
- The `**Now:**` line above says what is being worked on; the agent keeps it current.

# 1 · Ember as a module of Shell
The threads, the chat and the usage pane as one module (D2).

## 1.1 · The module
> tags: #ember

### [x] 1.1.1 · Ember as a module, unchanged
> id: S002 | needs: none | size: M | tags: #ember | test: cargo test --manifest-path core/Cargo.toml | see: ../Shell/.probe/shot/shell-ember-light.png, ../Shell/.probe/shot/shell-ember-dark.png
- [x] 1.1.1.1 · Everything thread-related in Ember's own views and core; every test passes; the screenshots look the same
