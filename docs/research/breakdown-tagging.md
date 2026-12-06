# Decision record: breakdown tagging

Status: **decided by the owner, 2026-12-05: "Yes, build it (Recommended)"**, both file
additions; built as below (decision 31 in the roadmap). Written 2026-12-05 at MOrg's
request, with Method Schedule's answers of the same day (section 4).

## What it is

A writer or an assistant director selects words in the script (`a battered lantern`, `MARA's
oilskin coat`, `the jeep`) and tags them as an element of a category: Hand props, Wardrobe,
Picture vehicles, Background and so on. Each scene then has a breakdown: the elements it needs, by category. The
breakdown goes to Method Schedule with the scenes, so the schedule starts with its elements
already filled in instead of someone typing them again from the script.

The categories offered first are Method Schedule's own, in its order: Background, Stand-ins,
Stunts, Hand props, Set dressing, Wardrobe, Hair and makeup, Picture vehicles, Animals, Practical
effects, Visual effects, Camera, Grip and electric, Sound and music, Special equipment, Extra
crew, Safety, Other. A writer can add categories of their own. Cast is not a tag category: the
cast comes from the character cues, as it does today, and a non-speaking role tagged as cast goes
with the other non-speaking characters.

This is the suite's story told in one feature: the tags are written once, in the script, and
read by the schedule (and, through the schedule, the budget).

## The question for the owner

Tags need a home in Storyteller's own file. Neither Open Screenplay Format nor Fountain has a
place for them, so storing them **adds to the `.mstory` file's contents**. It does not break the
format: every version of Storyteller still opens the file. But it is a change to what the file
holds, so it is the owner's call.

## 1. What goes in the file

Inside the package's `script.osf`, as our own `method_storyteller_…` extension, which is how
script notes, locked pages and bookmarks are already kept (other apps ignore it):

- **The elements**, once, in a top-level section `<method_storyteller_breakdown>`: each element's
  id (stable for the life of the script: a rename keeps it), category and name, and optionally a
  quantity (12 extras). The categories, in order, with their colours.
- **Where each tag sits**: a `<method_storyteller_tag element="…" at="…" length="…" text="…"/>`
  child on the paragraph, like a script note's range. `text` is the tagged words themselves, so
  a tag whose position has drifted (an edit made elsewhere) is found again by its words, and one
  whose words are gone stays on its paragraph, untied from the text, rather than being lost.
- **A scene-level tag**, for an element a scene needs that its text never names (a stunt
  coordinator, a fog machine): the same child on the scene heading, with no range.

`production.json` stays as it is. Keeping the tags in `script.osf` means a package unzipped
and opened in another OSF app still carries them, and Storyteller's own rule (production data
lives in the script document where it can) holds.

## 2. What older versions of Storyteller do with such a file

Checked in the code of 0.8.0, the current release:

- **It opens normally.** The extension is data 0.8.0 does not model, so it keeps it: the
  top-level section is kept whole, and each paragraph's unknown children are kept with the
  paragraph and written back unchanged on save.
- **It does not show the tags**, and it cannot update them. Text edited in 0.8.0 next to a tag
  leaves the tag's position stale; the newer version then finds the tag again by its words
  (section 1). A paragraph whose type is changed in 0.8.0, or which is split, loses the tags on
  the changed part; the elements themselves are never lost, since they are listed once at the
  top.
- **Nothing breaks**: no error, no refusal, no changed text.

So the cost of an older copy is a tag that may need placing again, never a damaged script.
Release notes for the version that adds tagging would say so in a line.

## 3. Other formats

- **`.fdx`**: the reference app keeps tags in sections we have seen only empty
  (`TagData`, `TagDefinitions`, `Tags`; research/v1-notes/fdx-format.md, Q3). Their filled shape
  is question 2 of the parity session (research/parity-session.md: tag a word, save). Until it
  is known, an `.fdx` saved by Storyteller keeps any tag sections it came with unchanged and does
  not write its own; saving says that tags are not kept, as it does for other things a format
  cannot hold. Reading tags from an `.fdx` follows once the shape is known.
- **Fountain**: no place for tags. Saving as Fountain says the tags are left out (the warning
  already lists what Fountain drops).
- **PDF**: nothing printed; a later option could print a breakdown sheet per scene.

## 4. How Method Schedule reads them

Through the script scenes file it already imports (`.mscenes`, production-spec §4.4), whose
version 1 reserves the field. Each scene gets the elements it needs, one entry each, in category
order and then by first appearance:

```json
"tags": [
  {"id": "e7", "category": "Background", "name": "Fishermen", "quantity": 12},
  {"id": "e2", "category": "Hand props", "name": "Lantern"}
]
```

| Key | | What it holds |
| --- | --- | --- |
| `id` | always | The element's Storyteller id, stable across renames; unique within the script |
| `category` | always | The category's name as the writer has it |
| `name` | always | The element's name |
| `quantity` | optional | How many, when more than one |

Adding the field follows the file's rules (an optional field, added); an older Method Schedule
ignores it. Method Schedule's answers (MSchedule, 2026-12-05):

1. **Categories**: names are free-form. Each is matched without regard to case against the
   schedule's own categories, then a short list of synonyms, and otherwise becomes a new
   category; offering Method Schedule's list keeps schedules tidy (section above).
2. **Per scene**, a unique list is enough. No counts of how often a thing is tagged; an optional
   **quantity**, which the schedule's sheets keep per element (Background, Animals and Extra crew
   add theirs to the day's totals). Left out when it is 1.
3. **No positions**: the scene is enough. Positions stay Storyteller's, for its own editing.
4. **No notes**: element descriptions live in Method Schedule.
5. **Ids**: Method Schedule matches by category and name today, so a rename in Storyteller would
   make a new element there and leave the old one on its sheets. Storyteller sends a stable `id`
   from the start; Method Schedule keeping it on its elements, so a rename updates the same one,
   is an addition to the schedule's file too (part of this decision, below).
6. **Cast** stays in `cast` and `nonspeaking`, as now. A tag that arrives with category Cast is
   taken as cast.
7. **Add, never remove**: assistant directors also tag by hand in the schedule, and a re-import
   must not undo their work. Like cast who no longer speak, elements no longer tagged in the
   script are listed for a person to remove.

Method Schedule's reader for the field follows once Storyteller writes it, through the same path
as its tagged `.fdx` import.

## 5. What it takes to build

About three pull requests, each small enough to review: the model and the OSF extension with
round-trip tests (including a file opened and saved by 0.8.0's reader); tagging in the editor
(select, Production > Tag As…, a category list, tags drawn as a faint underline in the
category's colour, a breakdown list per scene in Scene Properties); and the `.mscenes` field
with Method Schedule's import. No new dependencies.

## Recommendation

**Build it, as above: tags in `script.osf` as our own extension, sent to Method Schedule in
`.mscenes` `tags` with a stable `id` per element, and Method Schedule keeping that id on its
elements so a rename in the script updates the same element.** Both file additions are part of
this one decision. It adds to the file without breaking it, older versions keep the tags
safe if not current, and it makes the script the single place a production's elements are
written. Reversible until the first release that ships it; after that, as with `.mscenes`,
changes are additive only.

Alternatives considered:

- **Tags in `production.json`** instead of `script.osf`: simpler to keep apart, but positions in
  a separate file go stale with every edit made anywhere, and an unzipped package loses them.
- **Scene-level tags only** (no tagged words): simpler still, and enough for the schedule, but
  writers and ADs tag by selecting words, and the words are what let a tag survive an edit.
- **Not now**: the schedule keeps its own breakdown, typed in by hand or read from a tagged
  `.fdx` made elsewhere.
