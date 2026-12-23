# Reports

One format for every report in every project, whoever writes it (a Claude thread, Codex, a Gemini agent in Antigravity or anywhere else). It grew from Antigravity's reports of 2026-12-19 (`farms_10_seeds_report.md`, `p326_full_review.md`, …): the same blocks and the same carousel. Added: the title is a short name, every `#` and `##` has a date line, pictures are kept inside the project, each report in its own folder, and cited by relative path, and the rules for merging.

A report is a plain file. Writing it and reading it need no app: any Markdown viewer (VS Code's or Antigravity's editor preview, GitHub, Ember) shows it with its pictures. The one exception is the carousel, which has a fallback (see Carousel).

## Where

- `<project>\reports\<file>.md`: one file per topic. `<project>` is the main project folder, never a worktree (`.worktrees\…` is deleted after the merge, its pictures with it).
- `<project>\reports\<file>.json`: next to its report, only when the report has data a tool or a later agent reads (see Data).
- `<file>` is the short name in lower case, every run of other characters turned into one `_`: `# City Maps` → `city_maps.md`.
- Pictures: `<project>\reports\images\<file>\<name>`. Every report has its own picture folder, named like its file (`city_maps.md` → `images\city_maps\`), and cites only the pictures in it. When reports merge, their pictures move into the receiving report's folder (see Merging).
- Nothing else goes in `reports\`: no `.md.metadata.json`, HTML, copies or plans.
- Why the project's root and not `library\`: Make Alive's `tools\publish.py --check` refuses any folder in `library\` other than `outputs\` and `references\`.

## Short names

- At most 4 words and 40 characters, in plain words: no code, brackets, `:` or subtitle after a dash. An item id may come first (`P326 Farms`). Seeds, versions and details go in the lead.
- The `#` title and every `##` heading are short names. `###` headings are free.
- When a name is already taken:
  - `reports\<file>.md` exists: it is the same topic, so your report goes into it as a section (see Merging). If it really is another topic, give yours a more specific name.
  - A `##` of the same name is already in the file: the newer section gets a word that tells them apart (`Farm Plots Seeded`), and the older keeps its name. One file never has two `##` headings with the same name.
  - A picture folder never takes a `_2`: `images\<file>\` belongs to `<file>.md` alone, so a folder is taken only when its file name is, which is handled above. Pictures a deleted report left in it are cited by nothing: the check lists them, delete them.
  - A picture of the same name is already in the folder (also when a merge moves pictures in): name the new one `<name>_2` (then `_3`, …) and cite that name. Never overwrite a picture.

## A report

In this order. Only 1 to 3 are required; leave out any block that has nothing in it.

1. `# Short name`: the first line.
2. `*2026-12-19 · #169 sub*`: the date, then who wrote it (the Ember thread and its account, or the app: `Antigravity`, `Codex`, `Gemini`). This top date line is the newest date in the file.
3. The lead: 1 to 3 sentences that say what was done or found and the verdict, with the numbers that matter in **bold**. Then, as needed, bullets with the run folder (a link) and the command.
4. The hero picture: the one picture that sums it up (a contact sheet, a before/after strip). If the report has a carousel, the hero is its contact sheet.
5. `## Pictures`: every full-size picture, in one carousel. When there is only one picture, write it on its own line, with no carousel.
6. `## Results`: one table of the checks and numbers. Values go in `code`; the ones that matter go in **bold**.
7. `## Notes`: a numbered list of what still looks wrong, what Nez must decide, and the next step. Each item starts with a **bold phrase.**
8. `## Usage` (if used, it is the last section): the accounts' limits.

Every `##` heading has its own date line right under it (a blank line between): the day that section was written or last changed, and who did it. When you change a section, change its date line and the top one.

More `##` sections with short names (for example `## What Changed`) may go between 4 and 7. A single report uses only `#` and `##`, because `###` is kept for merging.

## Pictures

- A picture is written `![Caption](images/city_maps/after.png)`: the path is relative to the report's folder and is always `images/<file>/<name>`, with forward slashes, where `<file>` is the report's own file name without `.md`. A report never cites a picture in another report's folder. Never write an absolute path (`/C:/…`, `C:\…`), `file:///`, `..`, a backslash or a raw space. Picture names should have no spaces; if one does, write it as `%20`.
- Copy the picture into the report's own `reports\images\<file>\` before you cite it, wherever it was made: `work\gated\`, a run folder, Antigravity's brain folder, a temp folder. Tools overwrite and clean up their own folders.
- The caption is never empty. Write it as `Label — what it shows (the key number)`.
- Delete any picture that no report cites any more, because disk space is short. The check lists them.
- Links to files and folders that are not shown inline: inside the project, relative to `reports\` (`[city_v2_710684](../work/gated/verify/city_v2_710684)`); outside it, `file:///C:/…` with `%20` for spaces. Links are not checked, since run folders get cleaned up.
- Notes that must stand out use `> [!NOTE]` or `> [!WARNING]`.

## Carousel

Several full-size pictures go in a carousel. The fence is four backticks followed by `carousel`. Put `<!-- slide -->` on its own line between two pictures, and nothing else inside:

`````
````carousel
![Before — Maribrook, 1,230 buildings](images/city_terrain/before.png)
<!-- slide -->
![After — Maribrook, 2,332 buildings](images/city_terrain/after.png)
````
`````

Antigravity shows this as a carousel. A standard Markdown renderer (CommonMark or GFM: VS Code, GitHub, marked, markdown-it, Ember's chat) cannot, because everything inside a fence is code: it shows the captions and paths as text, not as pictures. Two fallbacks keep the pictures visible there:

1. The hero above the carousel is a contact sheet of its pictures, and it shows in every viewer. The check refuses a carousel with no picture above it, in its report (single) or in its `##` section (broad).
2. `python -I C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Modules\Ember\library\agent-docs\reports\check.py --plain <report.md> [<out.md>]` writes a copy in which every carousel is plain pictures, each with its caption in italics under it, and every path is rewritten to work from the copy's folder. The default is `%TEMP%\reports_plain\<project>\<file>.md`. Open the copy in any viewer. It is a view: never keep it in `reports\`. (VS Code's preview may refuse pictures from outside its open folder. A browser does not.)

## Data

- `<file>.json` holds what a tool or a later agent reads: numbers, seeds, run folders. It holds no prose and no pictures.
- It is one JSON object keyed by section name: the report's `#` name for a single report, and the `##` names once it is merged (`{"City Generation": {"seeds": 10, "errors": 0}}`).
- When reports merge, the source's keys move into the broad report's `.json` unchanged. A key is renamed only when its section is renamed.

## Merging

A topic has one file. A topic is one part of the project (city maps, farms, the chat window), not one task.

1. Before you write, look in `reports\`. If a file on your topic already exists, your report goes into it as a section. Otherwise, write a new file. Two files on one topic are merged in the same way.
2. A section is a single report moved one level down: its `# Name` becomes `## Name` and its `##` headings become `###`. Its date line, lead, hero, carousel, table and notes are copied as they are, except the picture paths (rule 7). The date lines under the old `##` headings are dropped, and the section's date line becomes the newest of them.
3. The newest section goes on top, right under the broad report's lead (sections are ordered by their date lines, newest first). Put a `---` line between sections.
4. To turn a single report into a broad one, write a new `# Broad name`, a date line and a broad lead (below) on top. Move the old report under it as the first `##` section, then rename the file and its `.json` to the broad name. Its pictures move into `images\<broad_name>\` by rule 7.
5. Nested merge (a broad report goes into another, or two broad reports become one): its `##` sections move over one by one, unchanged, each placed by its date among the others. Nothing goes a level deeper, so there is never a `####`. Its `#` title and top date line are dropped, and its pictures move into the receiving report's folder by rule 7. Whatever its lead says that still holds goes into the receiving lead, and its section list joins the receiving one. A `##` name that is already taken follows Short names.
6. Remove the sources' `## Usage` sections. A broad report may keep one current `## Usage`, as its last section; the section list leaves it out.
7. Pictures move with their section into the receiving report's folder, `images\<target>\`, where `<target>` is the receiving report's file name without `.md`:
   1. Copy each picture the source cites into `images\<target>\`. If a picture of that name is already there, name the copy `<name>_2` (then `_3`, …). Never overwrite one.
   2. Check that each copy is byte-equal to its original (the same SHA-256) before you remove the original.
   3. Rewrite each path in the moved section, from `images/<source>/<name>` to `images/<target>/<name>` (or the `_2` name).
   4. Remove the source's picture folder once it is empty.
   The check refuses any picture outside the report's own folder, so a path left unrewritten fails. To change a picture, add a new file under a new name and never overwrite the old one, since an older section may still cite it.
8. A plan (a brief, an implementation plan, a task list) is not a report. If a report covers the same work, the plan is dropped, not merged: delete it.
9. A source from outside `reports\` (Antigravity's brain folder, a worktree, `library\outputs\`): copy its pictures into the `images\<target>\` of the report you are writing (byte-equal, as in rule 7), rewrite their paths as `images/<target>/<name>`, fit its title and headings to Short names, and leave out its `.md.metadata.json` and any other app files.
10. After merging, update the broad report's top date line, lead and section list, and run the check. Then delete the sources (`.md` and `.json`), their emptied picture folders and every picture that no report cites any more. Disk space is short, so nothing merged is kept twice.

## A broad report's lead

Under `# Broad name` and its date line:

- 1 to 3 sentences on what the topic covers and where it stands now: the newest verdict, with the numbers that matter in **bold**.
- The section list: one bullet per `##` section, in the file's order (newest first): `- **Section Name** · 2026-12-19 — its verdict in a few words`. The names and dates must match the headings and their date lines.
- Nothing else: no hero, carousel, table or notes of its own. Those belong to the sections.

```
# City Maps

*2026-12-19 · #169 sub*

What the city's map previews look like now: terrain and streets are done, rivers still end bluntly.

- **Streets And Rivers** · 2026-12-19 — streets done, river mouths blunt
- **City Terrain** · 2026-12-18 — terrain done, **2,332** buildings

## Streets And Rivers

*2026-12-19 · #168 sub*

Lead, hero picture …

### Pictures
### Results
### Notes

---

## City Terrain

*2026-12-18 · Antigravity*

…
```

## Check

`python -I C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Modules\Ember\library\agent-docs\reports\check.py <project>\reports` (or name one or more files). It checks:

- the title, the file name and the top date line; that every `##` has its own date line; that the top date is the newest;
- one `#` heading, no `####`, no `###` before a `##`; `##` names are short names and never repeated;
- a broad report (one with `###`): its sections are newest first and its section list matches them;
- every picture: a relative `images/<file>/<name>` path inside the report's own folder, the file exists, the caption is not empty;
- the carousel blocks, and a hero picture above each;
- given a folder: nothing but `.md`, `.json` and `images\`; each `.json` has its `.md`, is an object, and is keyed by the report's names; no picture that no report cites.

It exits 1 if anything is wrong. `--plain` writes the view described under Carousel. Its tests: `python -I -m unittest discover -s C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Modules\Ember\library\agent-docs\reports -p test_check.py`.

## Antigravity

- Antigravity keeps its own reports ("artifacts") in its brain folder (`%USERPROFILE%\.gemini\antigravity\brain\<conversation>\`), with absolute picture paths and a `.md.metadata.json` next to each. They are drafts; the report is the file in `<project>\reports\`.
- A Gemini agent writes its report straight into `<project>\reports\` in this format, with relative paths. A draft that is already in the brain folder is brought in by rule 9 of Merging and then deleted from the brain folder, together with the pictures that only it used. Antigravity's own state in that folder (`.system_generated\`, `.user_uploaded\`, scratch code and data) is not a report: leave it.
- Its reports said it embeds pictures in an artifact only from its own artifact folder. A project report does not rely on that, because it is read in any Markdown viewer instead. Whether Antigravity's artifact view shows a project report's pictures: not checked.
