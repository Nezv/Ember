# Ember · Specs

Ember is the agentic-coding module of Shell (`Desktop\Shell`): Claude Code worker threads on two accounts in one chat window, their status, the front door a Master chat uses to start and steer them (the `tandem` skill), and the accounts' usage in the right pane. It is a Rust crate (`core/`, `ember_core`) and Svelte views (`ui/`) that Shell's one build includes; it was the whole of Tandem before Tandem was split into Shell and Ember (2026-12-03). Done means every Make Alive, Shell and Ember worker runs in it, and a Master never has to look at a terminal.

Nez directs; the agent builds. Everything under Priorities, Decisions, References and Answers is Nez's: the agent never changes or removes those lines, only adds the ones Nez sends, said in chat (then marked `· chat`). Entries: `- **D1** · 2026-12-03 · text`, with `  - supersedes: D3` when a decision replaces another; references `- **R1** · ` + a path in backticks + ` · what to take from it`; answers keep the question's id, `- **Q2** · date · the answer`.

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
- **D18** · 2026-12-13 · "We won't launch, but they must be listed on the history button. When switching land on a new chat interface. Switch the list on project ofc, each project has it's own list of threads." (saved threads come back at a restart ended, under History, none relaunched and nothing asked; switching project shows that project's list and lands on a fresh new-chat page) · chat 2026-12-13
- **D19** · 2026-12-13 · "Keep the app Black/White/Grey, no orange tone, nor blue, except the icons." (the theme slice) · chat 2026-12-13
- **D20** · 2026-12-13 · "I don't want any locks, the app must ask for admin perms once and then stay enabled on computer restart." + "Shell also needs that tray icon, and start on windows start" (the Breeze slice) · chat 2026-12-13
- **D21** · 2026-12-13 · "Move project selection to the top of the left panel. It expands the list of projects downwards. Center the name. List symbol to the left of it, end of the panel, config to the right end. Below it, buttons for Threads, New Thread, Map, Filter, History, Theme. Search Threads goes away... We shall have no tabs on the top... Maps must inherit [Make Alive's] tools/project_map.html and I'll teach agents to update it. The current map logic can go away... Nothing changes on the leftmost vertical menu, that's Shell menu." + "The symbol may be connected to the project name and open the project list as it does... Pair with Map. Also everything else fallsback to the New Thread one... I won't use keys for anything, remove those... Newest, the thread report pane from today must have it's logic deleted." (the panel/map slice; a map box opens its newest thread's chat) · chat 2026-12-13
- **D22** · 2026-12-13 · "Agentic chats can be empty, as if waiting on a message, you may keep the Ember symbol in the middle when having no thread, but the new thread button must be replaced by a simply keeping the chat box in the bottom and allowing the user to choose effort, model and account, as well as the type of thread it's opening." (the new-chat page is a composer: account, kind/item, short name, model/effort and the first message; sending with none starts an empty waiting thread) · chat 2026-12-13

- **D23** · 2026-12-22 · "We should have Workstation Remote and Workstation Desktop, and their functions shall be the same, share the same chats, share the same configs, synced back and forth via securely via Tailscale." + "Unblock it as much as you can, and redesign the UI based on the new changes." · chat 2026-12-22
- **D24** · 2026-12-22 · "New Thread in Desktop is still wired to the old "S###" and "F###" thing, that panel should be gone and kept only the top controls." · chat 2026-12-22
  - supersedes: the kind, item and short name of D22
- **D25** · 2026-12-22 · "Controls don't adapt to providers. When selecting claude models we should have sub or main selection." + "Android one doesn't list threads in terms of newest to oldest. Running threads get lost in the huge list." · chat 2026-12-22
- **D26** · 2026-12-22 · "I'm ok with the JSON we can wire to those "Run" panels that pop up." · chat 2026-12-22
- **D27** · 2026-12-22 · "You designed it backwards. Android was the most up to date workflow, if anything, Ember should have became more like Workstation in Android. The UI was allow to change but the colour theme? The buttons on the botton for multiprovider Usage, Reports, Evaluator, those we a must. They look way better than side panels." · chat 2026-12-22
  - supersedes: the left panel of D21, and D18's landing on a new chat (Android lands on the project's Orchestrator)
- **D28** · 2026-12-22 · "Beside the settings button, we shall have the theme swap." · chat 2026-12-22
- **D29** · 2026-12-22 · "We should, every time we click "Run", open an evaluator pop-up to click "Evaluate", that if, the thread has ended, the "Evaluate" should contain both the thread's completion report and the "Instructions" it was working on, the prompt. This is to guarantee we have a way of analysing smaller models working on random tasks, we'd run a better model to verify any caveat and spec divergent implementation. The only thing seen by the Evaluator model should be a simple one line header. "Evaluate this agents work against the provided task instructions" + "Instructions" + "Report", also allow the Evaluate pop-up to append or split batches of waiting evaluations, as well as sending them all in for the evaluator." · chat 2026-12-22
- **D30** · 2026-12-22 · "The tabs will stay mobile only, and be moved around." + "Orchestrator chat simply moves back to above the Threads list, bring back the old format, project at the top, then per project Orchestrator, followed by Evaluator, then the threads listed, history control at the top. This covers the first 2 tabs." + "Reports shares the right side panel with Usage" + "Old usage and quota metrics are replaced by the Usage tab with all providers and account." + "Our theme button stays at the bottom of the left panel, with settings." On the phone: "That's where I said there should be a theme button beside settings." · chat 2026-12-22
  - supersedes: D27 for the desktop (the phone keeps the tabs and the bottom bar)
- **D31** · 2026-12-22 · "Allow CTRL + MOUSE 3 for zooming in and out, dynamic font size." + "I'm appending to you how Claude Desktop looks when the tabs are collapsed, when we are opening a new chat, when panels show up, after we message, I believe we can do something similar in terms of UI, keeping our panels with their functionality. The controls can stay where that context bar is instead of the top of the panel." · chat 2026-12-22
  - note (agent): read as Ctrl and the wheel; Ctrl and a middle click, or Ctrl+0, goes back to 100%. The browser on the phone has its own zoom.
- **D32** · 2026-12-22 · "Also for all of them, there's no need to keep "Provider" selection. The list should be small enough so we can pick from 5-6 buttons." Opus 5.6, "Sonnet 5.6 (default worker)", Astra 6.3, Neon 4, Carbon 4. · chat 2026-12-22
- **D33** · 2026-12-22 · "Next compact a bit the Usage tab, redesign the panel, it's too dense with too many sub panels, reduce text, call it Quotas no need to make Provider Quotas explicit. No need for explicit "Main" or "Codex" so on. Keep the icon colours. and merge all providers into a single heatmap, no sub/main, you'll need all" · chat 2026-12-22
  - note (agent): D33 and D34 were D30 and D31 in the old Ember folder; D33 changes the look and the name of D30's Usage tab, not its place.
- **D34** · 2026-12-22 · "This gargantuous follow up compact message is horrific. Change it to "Resume". The agents needs nothing else. Also where do I even tweak context size?" · chat 2026-12-22
  - note (agent): only the chat shows "Resume"; the agent still gets the summary, without it it would start blank.

- **D35** · 2026-12-23 · About the settings page (Appearance, the Orchestrator's replies, Claude's context, each seat's model): "these settings they are completely off. They should disappear from both don't you think? Like honestly chats must have their config fixed. Just like normal agentic chats. Not in some hidden tab." · chat 2026-12-23
- **D36** · 2026-12-23 · Of three designs: "It's definitely a blend. Take from B and ensure these. 1. Definitely reports with company logos. 2. Evaluator page too looks stunning. 3. Quotas has a lot of space, we should add the names and dynamically fit in Android. 4. Quotas stay as it's own page in both Desktop and Android. Sharing the panel with Reports. Maybe it can have a unique way of toggling the right panel that way." · chat 2026-12-23
  - supersedes: D33's "No need for explicit "Main" or "Codex"" (the names are back), D27's and D30's tabs on the phone (B has the bottom bar alone)
  - note (agent): B = the chat's choices inside its message box, New thread as the list's first row, one way around on the phone (Chats, Evaluator, Reports, Quotas). The right pane's toggle: one button for Quotas and one for Reports, each opens the pane on its page and closes it when pressed again.

- **D37** · 2026-12-23 · "Tags in chats, these P333 style tags, I need changes on them, it's weird and we might drop them, the idea that reports should have tags is best, in an ideal world, agents with defined tasks would create/edit a specific section in an already existing markdown. [...] they should be very few, per theme and display exactly these names, Zombies & Enemy Groups, City & Points of Interest, Survivors & Wardrobe, Buildings & Looting, Sound & Visual Effects, Quality & Performance, so on, displayed as these names, they may have read or unread statuses, for their sub sections that the agents edit or create, which are collapsible, sections should be concise since it works as a preview. The HTML if still exists should be dropped and ingested. Images in them are all centralized. [...] 4 agents could be working on D01 S01 [...] D as in Division and S as in Section." · chat 2026-12-23
  - supersedes: the ids in front of chat names of D8 and D11 (the plan and the map keep theirs)
  - note (agent): a chat's name shows without `P370`, `S012`, `F002`; what it works on is kept apart as its section. D07 Weapons & Combat and D08 Play & Controls in Make Alive are the agent's, for what fits none of the six.
- **D38** · 2026-12-23 · "ensure that the latest version lives in Workstation, then we'd git the repos inside Workstation, not GitHub, we'd have Workstation's organization and still have individual git. Once this is done, we're deleting the duplicate projects in GitHub" · chat 2026-12-23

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

1. Read this file and the plan.
2. Take the item Nez names, write it on the plan's `**Now:**` line.
3. A new decision is checked against the others as it is written; a contradiction becomes a question for Nez.
4. Close: tick the item and its details, add what Nez must judge to `VERIFY.md`, redraw the pages, commit.
5. Report to Nez in plain words, no code: what changed, what to look at, any new question.

### Done means

- It works: the tests that cover it were written first, watched fail, and pass.
- It was seen: anything to look at, listen to or play has its check in `VERIFY.md`, with a path for every check.
- Nothing settles a question that is Nez's to answer.
