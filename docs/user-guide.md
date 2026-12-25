# Method Storyteller user guide

Method Storyteller is a screenwriting app. You type, and it formats the script the way scripts
print. This guide covers the basics; Help > Keyboard Shortcuts lists every key.

(⌘ is the Command key on a Mac. On Windows and Linux, use Ctrl instead.)

## Start a script

Open the app and start typing. The first line is a scene heading: type `int. kitchen - night`
and it shows as `INT. KITCHEN - NIGHT`. Press Enter to write action under it.

To open a script you already have, choose File > Open (⌘O). Method Storyteller opens Fountain
(`.fountain`, `.spmd`, `.txt`), Open Screenplay Format (`.osf`), `.fadein` and `.fdx` files.

It also imports scripts typed elsewhere: `.docx`, RTF (`.rtf`), Markdown (`.md`)
and `.highland` files. Each paragraph becomes an element by its layout or its shape: `INT.` and `EXT.` lines
become scene headings, a name in capitals with text under it a character and dialogue, and so
on. Bold, italic and underline are kept. An imported script opens unsaved, and Save asks where
to keep it.

A `.docx` script comes in as it reads in a word processor, with tracked changes taken as accepted. Comments,
footnotes, hidden text, and running headers and footers become script notes, which never print. Pictures,
charts and automatic list numbers are left out. Take the password off a protected file first.

## Write without formatting by hand

Each paragraph of a script is an element: scene heading, action, character, parenthetical,
dialogue, transition or shot. The element at the caret shows in the bottom left of the window,
and you can pick another one there.

- **Enter** ends the element and starts the one that usually comes next: after a scene heading,
  action; after a character name, dialogue; after dialogue, the next character.
- **Enter on an empty element** changes its type, so an empty action becomes a scene heading.
- **Tab** and **Shift-Tab** change the type of the element you are in: action to character,
  dialogue to parenthetical, and back.
- **⌘1 to ⌘7** set the element directly: scene heading, action, character, parenthetical,
  dialogue, transition, shot.
- **Shift-Enter** starts a new line inside the same action or dialogue paragraph.
- **Backspace** at the start of an element joins it to the one before.

As you type a character name, a location or a time of day, names you have used before are
offered. The arrow keys choose one, Enter or Tab takes it, Escape closes the list, or keep
typing.

## Find your way around

- The **scene navigator** on the left lists every scene with its page. Click one to go there.
  View > Scene Navigator (⌘⇧N) shows or hides it.
- **Pages** shows the script as separate pages, as they print. **Draft** shows one continuous
  column. View > Page View (⌘⇧P) switches between them.
- **Zoom** with ⌘= and ⌘−, and ⌘0 returns to actual size.
- The status bar shows the page you are on and how many pages the script has.
- **A writing goal** (View > Writing Goal…) sets how many words or pages to write in a sitting.
  The status bar counts from when you set it, or from when you open a script: `Goal: 412 of
  1,000 words`, then `Goal reached`. The goal stays until you choose No Goal; the count starts
  again with each script you open.
- **Focus mode** (View > Focus Mode, ⌘⇧F) hides the navigator, the toolbar and the status bar,
  so only the script shows. The same keys bring them back. A problem, such as a save that
  failed, still shows at the bottom.

## Title page and scene numbers

File > Title Page (⌘⇧T) sets the title, credit, author, contact and the other title page fields.
Production > Number Scenes numbers every scene; Production > Remove Scene Numbers takes them off.
View > Show Scene Numbers shows or hides them. In Number Scenes, **Show in the left margin** and
**Show in the right margin** choose where they print; the choice is kept in the script.

## Revisions

Production > Revisions… holds the revision sets (White, Blue, Pink …). With Production >
Revision Mode on, what you change is marked in the active set. Revised text shows in the set's
ink, each changed line gets the set's mark in the right margin, and a revised page carries the
set's name and date under its page number, on screen and in the PDF. View > Show All Revision
Sets, Show Active Revision Set and Hide Revisions choose which marks show. View > Revised Page
Colours shows revised pages in their set's colour.

File > Export PDF… (⌘E) issues all pages, revised pages only, a page range such as `12-18, 22A`
or the pages of a range of scenes such as `12-15`. **Clean copy** prints the same pages with no
marks, labels or colours; **Coloured revised pages** prints revised pages in their set's colour
(otherwise every page is white, for coloured paper). **Watermark** prints a line of text, such as
a reader's name or `CONFIDENTIAL`, large and light across every page, under the script. It is
not kept: each export asks again. It prints in Courier Prime, like the script, so it takes the
letters of Latin-alphabet languages; letters that font does not have (Chinese, Japanese, Arabic,
Hebrew and others) print as blanks. From the command line:
`method-storyteller pdf script.fountain --watermark "READER COPY"`.

Production > Lock Pages keeps every page's number from then on, and offers to turn on Revision
Mode with it. New text flows onto A-pages (`12A`, `12B`), a page that loses text stays short,
and pages whose text fits on one print together as `7-8`. Production > Unlock All Pages numbers
the pages straight through again; both are one Undo. Production > Lock A-Pages locks the A-pages
there are now too, so later pages letter around them (`12AA` before a locked `12A`), and
Production > Unlock A-Pages takes the newest of those locks away.

## Save and export

- **File > Save** (⌘S) saves the script. A new script is saved as a `.mstory` file unless you choose
  another format with File > Save New Scripts as….
- **Fountain** is plain text that any text editor opens. **Open Screenplay Format** is structured
  XML that keeps more production detail. Both are open formats you own.
- **File > Export PDF** (⌘E) writes a PDF ready to print or send.
- File > Export also writes `.fdx`, Open Screenplay Format and Fountain copies.
- **File > Export Plain Text…** writes the script as it reads on the page, with no markup.
- **File > Export for Method Schedule…** writes the scenes as a `.mscenes` file for Method
  Schedule's File > Import Script: each scene's number, heading, page, length in eighths and
  speaking characters, with its title, summary and act, so the schedule's pages match the
  script's. From the command line: `method-storyteller export-scenes script.fountain`.
- **Production > Reports…** shows the scene, location, character and cast reports. Pick one
  at the top; Export CSV… writes it for a spreadsheet, and Export PDF… prints it as a table on
  landscape pages, with the column heads on every page. From the command line:
  `method-storyteller report script.fountain scenes scenes.csv` (or `locations`, `characters`,
  `cast`; a `.pdf` name prints the table).

While a script has unsaved changes, the app copies it every minute to the `Recovery` folder in
its data folder, so a crash or a power cut costs at most a minute of work. The copy keeps tags, revisions and
locked pages as well as the words.

## Get help

- Help > Report a Bug opens a bug report in your browser with the app version and your system
  filled in. Nothing is sent until you submit it yourself.
- Help > What's New lists what changed in this version.
- Help > Licenses and Notices shows the licences of Method Storyteller and what it includes.

Method Storyteller is free and open source, under MIT OR Apache-2.0. It needs no account and
works offline.

## Breakdown tags

Tag what a scene needs, so Method Schedule's breakdown starts filled in. Select words (`the
lantern`) or put the caret in one, and choose Production > Tag As… (⌘⌥T). Pick a category
(Background, Hand props, Wardrobe and the others Method Schedule uses), or type one of your own,
and name the element. Tagged words get a thin underline in their category's colour. On a scene
heading with nothing selected, Tag As… tags the whole scene, for something it needs that no
words name (a wind machine).

Scene Properties lists the scene's breakdown, and Remove takes an element off the scene. File >
Export for Method Schedule… sends each scene's elements with it. Tags are kept in `.mstory` and
Open Screenplay Format files; Fountain and `.fdx` leave them out, and saving says so.
