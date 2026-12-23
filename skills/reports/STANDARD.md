# Reports

What a person reads about a project (D37). Ember shows them; any Markdown viewer does too.

- `<project>\reports\D##_<word>.md`: one file per **division**, a large theme of the project. Few of them, and only the person adds one. Its first line is `# D01 · Zombies & Enemy Groups`: the name is shown exactly as written.
- A **section** per theme inside it: `## S01 · Zombie Models`. Several agents may work on one section (faces, clothes, wounds). A new theme takes the next free `S##`; tags never change.
- A section says how things are now. When work changes that, its section is rewritten in place: no history, no evidence, no run folders, no other report files.

```
## S01 · Zombie Models
> 2026-12-23 · #200

One to three plain sentences: what there is, and what matters about it.

![What it shows](pictures/zombies_group.jpg)

### Details
Tables and numbers.

### Open
- What is left, or looks wrong.
```

- The `> ` line: the day it was last changed, and the number of the Ember thread that did it (its company's mark is shown; leave it out when there is none).
- Shown at once: the sentences and the pictures. `###` parts are closed until pressed.
- Pictures: in `reports\pictures\`, JPEG where possible, at most 1400 px wide, each with its words. One that no section names is deleted.
- Before editing, read the file again: others may be writing in it. Touch only your section.
- A section is unread for the person until opened, and again when its text changes.
