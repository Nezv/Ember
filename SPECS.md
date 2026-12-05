# Ember · Specs

Ember is the agentic-coding module of Shell (`GitHub\Shell`): Claude Code worker threads on two accounts in one chat window, their status, the front door a Master chat uses to start and steer them (the `tandem` skill), and the accounts' usage in the right pane. It is a Rust crate (`core/`, `ember_core`) and Svelte views (`ui/`) that Shell's one build includes; it was the whole of Tandem before Tandem was split into Shell and Ember (2026-12-03). Done means every Make Alive, Shell and Ember worker runs in it, and a Master never has to look at a terminal.

Nez directs; the agent builds. Everything under Priorities, Decisions, References and Answers is Nez's: the agent never changes or removes those lines, only adds the ones Nez sends, from the page's inbox (`ws inbox`) or said in chat (then marked `· chat`). Entries: `- **D1** · 2026-12-03 · text`, with `  - supersedes: D3` when a decision replaces another; references `- **R1** · ` + a path in backticks + ` · what to take from it`; answers keep the question's id, `- **Q2** · date · the answer`.

These entries came from Tandem's SPECS when it was split (2026-12-03), with their ids; the others are in Shell's and Breeze's SPECS. The decision to split and to carry the threads over by hand is in Shell's SPECS.

## Priorities

## Decisions

- **D2** · 2026-12-03 · "Only the module is Ember." The threads, the chat and the usage pane are one module, **Ember**, for agentic coding; the UI around it is a separate thing, the **Bench** shell. · chat 2026-12-03
  - note (agent): Shell's SPECS rename Bench to Shell ("About the name, it's Shell everywhere", chat 2026-12-03).
- **D8** · 2026-12-03 · About the threads: "...list all threads that worked under it, their names should be short, contain the S### tag... check the instructions sent during thread creation and sort, it should always belong somewhere and have a short name." · chat 2026-12-03
- **D9** · 2026-12-03 · "Project goes in the middle, project changes under the bottom left button, it also changes root, and swaps sessions accordingly, a project will never touch another one and the Projects button should show what projects have active sessions." · chat 2026-12-03
- **D10** · 2026-12-03 · "Can we have a feature in Ember that opens the project like this? The diagram would go where the chat stays. It should be fast and be generated from PROGRESS.md, which I expect to be deterministically structured. Clicking the boxes shall expand it and list all threads that worked under it; their names should be short, contain the S### tag and open their final report in the left panel on click." (the picture: R1) · chat 2026-12-03
- **D11** · 2026-12-03 · "If a thread is a fix then it's not a step, it's F### and doesn't count to the project bigger picture, hotfixes can't appear in the project graph." A fix is listed in its project's FIXES.md, not PROGRESS.md; its thread is titled `F### Short name`; the map leaves it out (extends D8 and D10, which are about the plan's items). · chat 2026-12-03

- **D12** · 2026-12-03 · "Replace the Fold button for a History one, it shows the ended threads on click, otherwise they do not show up, folders and dropdowns are gone." · chat 2026-12-03
- **D13** · 2026-12-03 · "I need you to improve the test suite to cover all workflows, everything a user will do, open, create a thread, change accounts, change projects." · chat 2026-12-03

- **D14** · 2026-12-05 · "Introduce image support. Pasting images from clipboard to the chat here in Ember should make available the image to the agents." · chat 2026-12-05
- **D15** · 2026-12-05 · "Agents reading an image should display it small in the chat." · chat 2026-12-05
- **D16** · 2026-12-05 · "Agents should have a way to show their work, a bigger view centred, with gallery commands < and > in case they have more." · chat 2026-12-05
- **D17** · 2026-12-05 · "Ember is the rebranded project, the Tandem folder should be gone, it's supposed to be dead code." · chat 2026-12-05

## References

- **R1** · `library/reference/ref_project_map.png` · the project map's look: a central box with the system, coloured boxes around it, orthogonal connector lines with short labels (D10)

## Questions for Nez

The agent adds a question here when a choice is not settled by the entries above, or when two entries disagree: `- **Q1** · the question`, then `  - options: A / B / C`, `  - picked meanwhile: A`, `  - asked: date`, and `  - from: conflict with D2` for a conflict. It keeps working with what it picked and never settles a conflict alone.

- **Q1** · Shown work (D16): does the big view open over the window by itself when an agent shows pictures, or does it wait in the chat?
  - options: it waits in the chat, large and centred, and a click opens it over the window / it opens over the window by itself
  - picked meanwhile: it waits in the chat (it never takes the window while you are typing)
  - asked: 2026-12-05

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
