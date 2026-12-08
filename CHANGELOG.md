# Changelog

What changed in each version of Method Storyteller, newest first. The app shows the section
for its own version in Help > What's New, once after an update.

## 0.9.0

### Fixed

- Every word of a script now prints. In some scripts, 0.8.0 and earlier versions left words
  off the printed page or the PDF: the ends of long character names, dual dialogue longer than a page, and double-spaced
  text where a page broke inside it. Your script itself is safe. If it has any of these, print or
  export it again.
- Copy, Cut and Paste work with other apps again. In 0.8.0 they worked only inside Method
  Storyteller.
- Words copied from one paragraph paste inside another without starting a new line, and Undo takes
  back a cut and a paste one at a time.
- Locked pages keep their numbers in more cases when dialogue runs across pages.
- On a Mac, an Open or Save window could make the app quit unexpectedly. It no longer does.
- On a Mac, Undo, Cut, Copy, Paste and Select All work in the name box of a Save window.
- Saving a script that has text set aside between `/*` and `*/` in a format that can't keep it
  (any but Fountain) now asks first. Before, that text was left out without a word.
- Choosing Don't Save and then not opening another script keeps the one you have, still unsaved.
- On Linux, saving under a name typed without its ending asks before replacing a script.
- A script with a very long paragraph or speech opens quickly.
- While the app runs, its icon is Method Storyteller's own, in the Dock and on the window.

### Added

- File > Open imports `.docx`, RTF and Markdown scripts. Each paragraph becomes a scene
  heading, action, character, dialogue or another element by its layout or its shape, and bold,
  italic and underline are kept. The imported script opens unsaved; Save asks where to keep it.
  Comments, footnotes and running headers in a `.docx` script become script notes.
- Breakdown tags: Production > Tag As… tags words, or a whole scene, as an element a production
  needs (a prop, a costume, twelve extras) in a category. Scene Properties lists each scene's
  breakdown, and File > Export for Method Schedule… sends it with the scenes. Earlier versions
  open a tagged script and keep the tags, without showing them.
- View > Writing Goal… sets a number of words or pages to write in a sitting, and the status
  bar counts toward it.
- View > Focus Mode (⌘⇧F) shows only the script: the navigator, toolbar and status bar step
  aside until you turn it off.
- File > Export PDF… can print a watermark: a line of text, such as a reader's name, large and
  light across every page.
- The command line: `method-storyteller info --json` prints the pages, scenes and characters as
  one JSON object, and `method-storyteller pdf --watermark "text"` prints a watermark.

## 0.8.0

### Changed

- The editor lays out and draws the script itself. Lines on screen break where they break on
  the printed page, and double-spaced dialogue is double-spaced on screen too.
- Bold, italic and underline show as styles, without the asterisks and underscores around them.
  View > Show Formatting Marks shows the marks again, faint. A `*` or `_` you type is kept as
  that character.
- In a script whose settings print a type in capitals (a multi-camera script's action), the text
  keeps the casing you type and is shown and printed in capitals. Saving it as Fountain, which
  cannot record that setting, writes it in capitals.
- Page view: a paragraph or speech that the page breaks inside now carries on at the top of the
  next sheet, with (MORE) and the continued name shown faint where they print. Draft view marks
  the page break between its lines.
- Updates on a Mac are checked more strictly: an update is installed only if its code signature
  matches this copy of the app, a version older than one already accepted is refused, and an
  update installed with an administrator's password leaves the app owned by the system as before.

### Fixed

- A note on the title page (`[[like this]]`) is saved to `.fdx` as a note, so it no longer
  prints in other apps, and it comes back when the file is opened again.
- A damaged `.mstory`, `.fadein` or `.highland` file is refused cleanly on every system.
- For developers: the control channel (`--control`) asks for the token each launch prints.

## 0.7.0

### Changed

- Long scripts draw faster: paragraphs well off screen are no longer laid out each frame.
- Typing in a long script is quicker: page breaks, page numbers and scene lengths on screen
  update half a second after typing stops, rather than on every key. Saving, printing and
  reports always use the pages as they are.
- Text boxes in dialogs and the find bar now have a visible border, in light and dark.
- A scene's colour stripe is easier to see on the light navigator. The colour saved in the file
  is the same.

### New

- Autocomplete lists are kept in the script: Production > Autocomplete Lists… shows characters,
  extensions, scene intros, locations, times and transitions. Add or remove entries, or rebuild
  them from the script. Saving after edits learns what the script now uses, and `.fdx` lists come
  in and go back out.
- Production > Tab After a Name Opens Extensions: with it on, Tab after a name in a character cue
  offers V.O., O.S. and the rest, in place of starting a parenthetical.
- File > Open reads `.highland` files. One opens as a new, unsaved script: Save asks where to
  keep it, in a format of ours.
- View > Show Outline shows or hides sections and synopses on screen. They stay in the script,
  and the setting is remembered.
- Bookmarks: Edit > Add Bookmark… names the paragraph you are in, and Go To has a Bookmark tab
  that lists them. They are kept in `.osf`, `.fdx` and `.mstory`; Save As Fountain says it will
  leave them out.
- Drag a scene in the navigator to move it, with everything in it, as one Undo. It can go to
  another place in its act or into another act; the act lines stay where they are. In revision
  mode the moved scene reads as revised.
- A selection can now cross paragraphs. Drag from one paragraph into another, Shift-click in
  another, or hold Shift and use the arrows past a paragraph's edge. Cut and Copy take all of it
  and pasting it back here keeps every element's type; typing, Paste, Backspace and Delete
  replace it as one Undo. Select All and ⌘A now select the whole script, not just the paragraph.
- In revision mode a new paragraph is marked whole, whether Enter splits it off or a paste
  makes it, and joining two paragraphs with Backspace leaves a mark where they met.
- Revision mode is kept in the script: a file saved with it on opens with it on, in `.fdx`,
  `.osf` and `.mstory`. Turning it on or off is one Undo.
- A script whose pages are locked in an Open Screenplay Format file keeps those pages: what
  no longer fits flows onto A-pages (`12A`), a page that lost text stays short, and pages whose
  text fits on one print as `7-8`. Pages locked in an `.fdx` file are kept and saved back, and
  will print the same way once their positions are read reliably.
- Production > Lock Pages keeps each page's number from then on, and offers to turn on revision
  mode with it; Production > Unlock All Pages numbers the pages straight through again. Both ask
  first and are one Undo, and locked pages saved as `.fdx` stay locked when opened again.
- Production > Lock A-Pages locks the A-pages there are now, so later pages letter around them
  (`12AA` before a locked `12A`); Production > Unlock A-Pages takes the newest of those locks
  away. Both are one Undo.
- File > Export Plain Text… writes the script as it reads on the page, with no markup.
- Scene, location, character and cast reports, as CSV from `method-storyteller report` and as
  commands: each scene's INT/EXT, location, time of day, page, length and speaking characters;
  each location's scenes and pages; and the scenes each character speaks in.
- Production > Reports… shows those four reports in one window, with their totals, and exports
  each as CSV or prints it as a PDF table on landscape pages, the column heads on every page.
  `method-storyteller report` prints the table when the file it writes ends in `.pdf`.
- File > Export for Method Schedule… writes the scenes as a `.mscenes` file that Method
  Schedule's File > Import Script reads, with this app's own pages and lengths, so nothing is
  estimated. `method-storyteller export-scenes` writes it from the command line.
- File > Open Recent's list is kept in `recent.json` in the app's data folder, the way every
  Method app keeps it, so the launcher can show your recent scripts. The list you had moves
  over on the first launch.

### Fixed

- File > Open Recent no longer lists a script twice when another Method app wrote its path in a
  different form, as can happen on Windows.
- A new revision set is named with today's date where you are. It used the date in UTC, so in
  the evening in the Americas it could carry tomorrow's date.

### Security

- Report CSV files put a `'` before any cell that starts like a spreadsheet formula (`=`, `+`,
  `-`, `@`, a tab or a carriage return), so script text is never run as one when the report
  is opened.
- The secure connection the update check uses carries four more fixes from its library
  (RUSTSEC-2026-0346 to -0349). None of them reached the way the app uses it.

## 0.6.0

### New

- Production > Number Scenes… chooses whether scene numbers print in the left margin, the
  right margin or both; the choice is kept in the script.

- File > Export PDF… issues all pages, revised pages only, a page range (`12-18, 22A`) or the
  pages of a range of scenes (`12-15`), as a clean copy with no marks, or on coloured revised
  pages.

- Revisions show on screen and print: revised text in its set's ink, the set's mark in the
  right margin of every changed line (and where text was taken out), and the set's name and
  date under the page number. View > Show All Revision Sets, Show Active Revision Set and Hide
  Revisions choose which; View > Revised Page Colours shows revised pages in their set's colour.

- Production > Revision Mode (⌘⇧R): what you change is marked in the active revision set, and
  text you take out leaves a mark where it was. Production > Mark Revised (⌘]) and Clear
  Revised (⌘[) act on the selection or the paragraph.

- Production > Revisions… lists the revision sets: add the next in the standard colours (White,
  Blue, Pink …), rename them, change their mark, choose the active one, delete one (its marks
  move to the set before).

- Production > Omit Scene replaces a scene with OMITTED, keeping its number and the scene itself;
  Production > Unomit Scene brings it back. All three file formats keep it.

- Production > Number Scenes… keeps existing numbers and letters new scenes (12A, 12B; A1 before
  the first), or numbers from any start and from the current scene on, and can leave out I and
  O. Production > Edit Scene Number… sets one by hand.

## 0.5.0

### New

- New scripts save as a `.mstory` package: one ZIP file holding the script as Open Screenplay
  Format and its production data beside it, with its own icon in the Finder. File > Save New
  Scripts as… still offers plain Open Screenplay Format and Fountain.
- Scene titles, summaries and colours: right-click a scene in the navigator > Scene Properties….
  The title shows in the navigator, the colour marks the row, and the summary shows on hover.
  They come in from and go back to `.fdx` files.
- Spell check in US or UK English (Edit > US English Spelling, UK English Spelling). The first
  launch of this version chooses from your region, after an update too.
- After the app closes without saving, the next launch offers the unsaved changes: open the
  copy, throw it away, or decide later. Saving, or choosing Don't Save, clears the copy.
- File > Close (⌘W) closes the script and leaves an empty one; File > Open Recent lists the last
  ten scripts.
- Production > Characters: every speaking character with their speeches, scenes, words and
  first scene; a name goes to their first line.

### Fixed

- Security: the certificate checks used when the app looks for updates are up to date
  (RUSTSEC-2026-0382 and RUSTSEC-2026-0381).

### Before you update

- Scripts saved as `.mstory` by this version open only in this version and later.
- If new scripts were set to save as Open Screenplay Format, they now save as `.mstory`
  packages. File > Save New Scripts as Open Screenplay Format sets it back.

## 0.4.0

### New

- Bold, italic and underline: Format > Bold (⌘B), Italic (⌘I) and Underline (⌘U) on the
  selection or the word the caret is in, and the editor shows the styles, with the markup faint.
- File > New TV Script offers a multi-camera half-hour: Cold Open, Acts One and Two, Tag, with
  lettered scenes (a new scene takes its letter), each scene on a new page with its speaking
  characters under the heading, dialogue double-spaced and action in capitals.
- Scripts that set an element to double spacing, to start each one on a new page, or to print in
  capitals now look that way on the page and in the PDF, and typing in a capitals element gives
  capitals.
- End of Act lines follow their acts: rename ACT TWO and its END OF ACT TWO follows, and a
  new act gets its End of Act line as you name it. Your own lines, such as END OF SHOW, stay
  as you wrote them.
- Each release's checksum list comes signed (`SHA256SUMS.minisig`).

## 0.3.0

### New

- Television acts: New Act (TEASER, COLD OPEN, ACT ONE, TAG) and End of Act lines, in capitals
  and centred, each act on a new page. In the element picker as B and E, and in Format.
- File > New TV Script: a one-hour or half-hour script laid out in acts, ready to write.
- Acts in the scene navigator, each above its scenes; a click goes into the act's first scene.
  Go To finds an act by its number or its name (2, TAG, ACT TWO).
- One universal Mac app for Apple silicon and Intel; it updates itself on both.

### Before you update

- Scripts with act lines saved by this version show those lines as action in 0.2.0. Update
  before opening them there.

## 0.2.0

The first release.

### New

- Write a screenplay with Enter and Tab moving between scene heading, action, character,
  parenthetical, dialogue and transition, and ⌘1 to ⌘7 to pick an element directly. Enter on
  an empty line opens the element picker.
- Character, location and time-of-day autocomplete, a guess at who speaks next, automatic
  (CONT'D), and smart quotes.
- Type INT. or EXT. and the line becomes a scene heading, also when a whole heading is pasted
  into an empty line.
- Spell check as you type: misspelled words are underlined, and Edit > Spelling… (⌘;) steps
  through them with suggestions, Change, Ignore and Learn.
- Cut, Copy and Paste in the Edit menu, and Select All, which selects the paragraph you are
  in. Keyboard Shortcuts lists their keys.
- Edit > Copy Scene, or a right-click on a scene in the navigator, copies the whole scene:
  pasted back it is the same elements, pasted elsewhere it reads as a screenplay. Pasting
  screenplay text in several paragraphs makes headings, action, characters and dialogue.
- The scene navigator: every scene with its number, page and length in eighths. A click goes
  straight into the scene's action, ready to type.
- Go To a scene or a page, find and replace with one Undo for Replace All, and rename a
  character everywhere at once.
- Pages laid out the way scripts print: Courier Prime 12 pt, standard margins, `(MORE)` and
  `(CONT'D)` at page breaks.
- Save in Open Screenplay Format, the standard for new scripts, or Fountain (File > Save New
  Scripts as).
- Open and save `.fdx` files, and Open Screenplay Format in a ZIP archive; export PDF with a
  bookmark for each scene.
- Script notes, revision sets and revised text, locked pages and A-pages, element settings and
  page layout, and the words spell check ignores carry over between `.fdx` and Open Screenplay
  Format, both ways.
- Fountain's boneyard (`/* … */`) is kept, and saving says what a format will not keep.
- On a Mac, double-click a script in the Finder to open it; `.osf`, `.fountain` and `.fdx`
  files show their own document icons.
- The first launch shows the sample script, Field Station; Help > Open Sample Script brings it
  back.
- Title page, scene numbers, page view and draft view, zoom.
- A Help menu: user guide, keyboard shortcuts, this list, bug reports, licences, and checking
  for updates.
- A command line tool, `method-storyteller`, that converts, paginates and exports without a
  window, and a control channel that drives the app from scripts.

### Known gaps

- No revision mode, printing or side-by-side editing of dual dialogue yet.
- Automatic updates on Apple silicon Macs only; elsewhere, download new versions from the
  website.
- The spelling dictionary is US English.
