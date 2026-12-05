# The parity session (M7)

One sitting with the licensed reference app, about 60 to 90 minutes, that settles the questions
the private corpus cannot ([v1-feature-inventory.md](v1-feature-inventory.md#most-of-the-parity-proof-needs-no-copy-of-final-draft),
[locked-pages.md](locked-pages.md), [pagination-calibration.md](pagination-calibration.md#open-questions)).
Nothing to type beyond a few words; every file is an invented script.

## Before you start

- The files are in `crates/engine/tests/fixtures/parity/` (written by `tests/parity_kit.rs`).
  Copy the folder somewhere handy.
- Make one empty folder for what you save, `parity-returned`. Save everything there under the
  names below, then hand the folder back. It holds only invented text, so it can go into the
  repository as test files.
- **Save As** to a new name every time, so the files from the kit stay as they were. When a
  step says "save FDX and PDF", save the script (`.fdx`) and print it to PDF with the same name.
- Keep the app's settings as they come, except where a step changes one.

## 1. Our files in the reference app (about 10 minutes)

For each of `1-full.fdx`, `1-tv.fdx` and `1-minimal.fdx`:

1. Open it. Note any message the app shows.
2. Look over it: the element types, bold, italic and underline in scene 1, the dual dialogue
   (MARA and BEN side by side), the scene numbers, the title page, the act breaks in the TV
   script.
3. Save FDX and PDF as `1-full-back`, `1-tv-back`, `1-minimal-back`.

Write down anything that looks wrong, in a line or two each (`notes.txt` in the folder).

## 2. Things no file in the corpus has (about 10 minutes)

In a new, empty script:

1. Type a scene heading and a line of action.
2. Add an **alternate** for that action line (a second wording of the same line).
3. Turn on the tags mode and **tag a word** in the action (any category).
4. Add a second scene, then **omit** it.
5. If the app can put a **picture** into the script, add any small picture.
6. Save FDX and PDF as `2-unseen`.

## 3 and 9. Locked pages and A-pages (about 20 minutes)

Open `plain.fdx` (about four pages).

1. Turn scene numbering on, if it is not.
2. Lock the pages (Production menu). Save FDX and PDF as `3-locked`.
3. In scene 1's action, add the word `slowly` at the end. Save FDX as `3-edit-word`.
4. Delete the whole action paragraph in scene 2. Save FDX as `3-edit-delete`.
5. Turn on revision mode (Production > Revisions, any set), and add a line of action at the end
   of scene 1: `The lamp goes out.` Save FDX as `3-edit-revised`.
6. Paste a copy of scenes 1 to 3 at the end of scene 1, so that page 1 overflows into A-pages.
   Save FDX and PDF as `3-a-pages`.
7. Paste the same three scenes again, twice more, so that the A-pages run on. Save FDX and PDF
   as `3-many-a-pages`. (Shows whether I and O are skipped, and what follows Z if it gets that
   far.)
8. Delete everything on one whole page, so two pages print as one. Save FDX and PDF as
   `3-merged`.
9. Unlock the A-pages, then unlock all pages (Production menu). Save FDX and PDF as
   `3-unlocked`.

Then, in `plain.fdx` again, number the scenes, add a scene between scenes 1 and 2 (any
heading), and one more between the new scene and scene 2. Save FDX and PDF as `3-a-scenes`.

## 4 and 5. Page breaks the corpus never shows (about 15 minutes)

1. Open `4-speech-at-break.fdx`, `4-dual-at-break.fdx` and `4-contd-at-break.fdx` in turn and
   save each as PDF only, under the same name. (A long speech across the break; a dual-dialogue
   pair just too long for page 1; the same speaker again after action, split by the break.)
2. Open `4-speech-at-break.fdx` again. In the mores and continueds settings, turn on scene
   **CONTINUED** at the top and bottom of pages. Save FDX and PDF as `4-scene-continued`.
3. Open `plain.fdx`. Set the line spacing to each preset in turn (**Tight**, **Loose** and
   **Very Tight**), saving FDX and PDF for each as `4-spacing-tight`, `4-spacing-loose` and
   `4-spacing-very-tight`.
4. Open `plain.fdx`. In Format > Elements, set Dialogue to double spacing. Save FDX and PDF as
   `4-dialogue-double`.

## 6. Keys (about 10 minutes)

In a new script, press each key in the list below and write down what the next paragraph
becomes (`keys.txt`, one line each):

1. Tab in an empty New Act paragraph.
2. Tab in an empty End of Act paragraph.
3. Tab in an empty Cast List paragraph, if the app has one.
4. Tab at the end of a character name you have typed (`MARA`).
5. Tab in the middle of a typed character name.
6. Shift-Tab in an empty Action, Character, Dialogue and Parenthetical paragraph.
7. Enter at the end of a New Act line, and at the end of an End of Act line.

## 7. Revisions on the page (about 10 minutes)

Open `plain.fdx`.

1. Turn on revision mode with the first revision set (its default name and colour).
2. In scene 1: change a word of the action, delete one line of Ben's dialogue, and add a new
   action line.
3. Switch to the second revision set. In scene 3, change a word in Mara's dialogue.
4. Save FDX as `7-revised`. Print to PDF three ways: as it comes (`7-revised`), with revised pages
   in their colours if the print settings offer it (`7-revised-colour`), and revised pages only
   (`7-revised-pages`).

## 8. Story tools (about 5 minutes)

In a new script with one scene: add a **Story Map** entry, set a **Structure Point**, and write a
**General Note** (any text). Save FDX as `8-story-tools`.

## Also: a scene's summary (about 3 minutes)

Open `plain.fdx`. In scene 1's scene properties, write a summary of two paragraphs (any text,
with a line between them), give the scene a title and a colour. Save FDX as `summary`.

## Afterwards

Before the returned files go into the repository, each is checked for personal fields (an
author, licence holder, registration or serial number, user or machine name, a file path) and
any found are removed ([CLEAN-ROOM.md](../../CLEAN-ROOM.md)). Each answer becomes a test with the returned file as its golden copy; the differences found are
fixed before V1.0 (ROADMAP, M7).
