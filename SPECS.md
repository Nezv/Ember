# Ember · Specs

Ember is the agentic-coding module of Shell (`GitHub\Shell`): Claude Code worker threads on two accounts in one chat window, their status, the front door a Master chat uses to start and steer them (the `tandem` skill), and the accounts' usage in the right pane. It is a Rust crate (`core/`, `ember_core`) and Svelte views (`ui/`) that Shell's one build includes; it was the whole of Tandem before Tandem was split into Shell and Ember (2026-12-03). Done means every Make Alive, Shell and Ember worker runs in it, and a Master never has to look at a terminal.

Nez directs; the agent builds. Everything under Priorities, Decisions, References and Answers is Nez's: the agent never changes or removes those lines, only adds the ones Nez sends, from the page's inbox (`ws inbox`) or said in chat (then marked `· chat`). Entries: `- **D1** · 2026-12-03 · text`, with `  - supersedes: D3` when a decision replaces another; references `- **R1** · ` + a path in backticks + ` · what to take from it`; answers keep the question's id, `- **Q2** · date · the answer`.

These entries came from Tandem's SPECS when it was split (2026-12-03), with their ids; the others are in Shell's and Breeze's SPECS. The decision to split and to carry the threads over by hand is in Shell's SPECS.

## Priorities

## Decisions

- **D2** · 2026-12-03 · "Only the module is Ember." The threads, the chat and the usage pane are one module, **Ember**, for agentic coding; the UI around it is a separate thing, the **Bench** shell. · chat 2026-12-03
  - note (agent): Shell's SPECS rename Bench to Shell ("About the name, it's Shell everywhere", chat 2026-12-03).

## References

## Questions for Nez

The agent adds a question here when a choice is not settled by the entries above, or when two entries disagree: `- **Q1** · the question`, then `  - options: A / B / C`, `  - picked meanwhile: A`, `  - asked: date`, and `  - from: conflict with D2` for a conflict. It keeps working with what it picked and never settles a conflict alone.

## Answers

## Gates

### Every session

1. Read this file and the brief (`ws brief`). Merge the inbox first if one is waiting (`ws inbox`).
2. Pick one item that can start now (`ws progress --next`), write it on the plan's `**Now:**` line.
3. A new decision is checked against the others as it is written (`ws conflicts --new`); a contradiction becomes a question for Nez.
4. Close: tick the item and its details, add what Nez must judge to `VERIFY.md`, redraw the pages, commit.
5. Report to Nez in plain words, no code: what changed, what to look at, any new question.

### Done means

- It works: the tests that cover it were written first, watched fail, and pass.
- It was seen: anything to look at, listen to or play has its check in `VERIFY.md`, with a path for every check.
- Nothing settles a question that is Nez's to answer.
