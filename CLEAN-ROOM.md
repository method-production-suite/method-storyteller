# Clean-room rules

Method Storyteller is an independent, clean-room screenwriting tool. It is not affiliated with
Final Draft or Fade In.

**Allowed sources**
- How screenplays are written and produced as a craft: industry page layout, element
  conventions, revision colours, scene numbering, locked pages and A-pages, public industry
  training material.
- Observed behaviour of other screenwriting tools, used normally through their UI by someone
  with a licence: what a menu does, what a file looks like after a save, what a printed page
  shows.
- Public manuals, help pages, release notes, tutorials, videos and reviews, read for behaviour
  and restated in our own words.
- Files those tools save or export, made from scripts we write ourselves, or real scripts kept
  in the private corpus (below).
- Open formats: Fountain (the spec at fountain.io), Open Screenplay Format, and `.fdx`, read as
  the XML it is.

**Never**
- Decompile, disassemble, debug or trace another vendor's binaries, or read their memory.
- Open, read or copy anything shipped with another vendor's app: templates, sample scripts,
  dictionaries, fonts, icons, images, bundled lists, help text.
- Copy another vendor's code, labels beyond a few-word industry term, dialogs or report
  layouts as designed, or manual text. Quote no manual in our notes.
- Copy GPL, LGPL or AGPL code, or port code from other open-source screenwriting projects.
  Their READMEs and docs are fine for concepts.
- Put a real script, or any text from one, into the repository, an issue, a commit or a log.

**Habits**
- Every research note under `docs/research/` says where its evidence comes from and states
  behaviour in our own words.
- The private corpus stays outside the repository (`STORYTELLER_CORPUS` names a manifest
  elsewhere); `cargo xtask corpus` refuses to run on a path inside the work tree and prints
  numbers only, never script text. `cargo xtask privacy` fails if a script or PDF is tracked
  outside the test fixture folders.
- Test fixtures are small and invented (the Field Station), written by us or by a test.
- Files saved by another app from our invented scripts (the parity session,
  `docs/research/parity-session.md`) are checked before they are committed: no author,
  licence holder, registration, serial number, user name, machine name or file path in them.
  Remove any such field, and say so in the commit.

Our own formats are open and documented here (`docs/spec.md`, `docs/production-spec.md`).
