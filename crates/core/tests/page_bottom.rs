#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

//! Everything prints: every word of a script is on some page, inside the page's body, however
//! long the paragraph, the name or the speech it is in.

use storyteller_core::layout::Layout;
use storyteller_core::paginate::{LineRole, lock_pages, paginate};
use storyteller_core::{Element, ElementKind as K, Script};

fn numbered(word: &str, count: usize, end: &str) -> String {
    (0..count).map(|n| format!("{word}{n}{end}")).collect::<Vec<_>>().join(" ")
}

/// The pages as they print: each one's number, and its lines.
fn printed(script: &Script, layout: &Layout) -> Vec<(String, Vec<String>)> {
    let line =
        |l: &storyteller_core::paginate::PageLine| format!("{} {} {}", l.row, l.col, l.runs.iter().map(|r| r.text.as_str()).collect::<String>());
    paginate(script, layout).pages.iter().map(|p| (p.label(), p.lines.iter().map(line).collect())).collect()
}

/// What is wrong with how `script` prints: words on no page, and lines outside the body.
fn problems(script: &Script, layout: &Layout) -> Vec<String> {
    let pages = paginate(script, layout);
    let bottom = layout.body_top + layout.lines_per_page;
    let mut out = Vec::new();
    let mut printed = std::collections::HashSet::new();
    for page in &pages.pages {
        // Where the last line on each row ended: no other starts before that, or past the page.
        let mut ended: std::collections::HashMap<u16, u16> = Default::default();
        for line in &page.lines {
            let length: usize = line.runs.iter().map(|r| r.text.trim_end().chars().count()).sum();
            let end = line.col + length as u16;
            if length > 0 && (ended.get(&line.row).is_some_and(|last| *last > line.col) || end > 80) {
                out.push(format!("page {} row {}: text over text, or off the page", page.number, line.row));
            }
            ended.insert(line.row, end);
            let text: String = line.runs.iter().map(|r| r.text.as_str()).collect();
            // `(MORE)` may hang one row into the bottom margin.
            if line.row >= bottom + u16::from(line.role == LineRole::More) {
                out.push(format!("page {} row {}: {text}", page.number, line.row));
                continue;
            }
            printed.extend(text.split(|c: char| !c.is_alphanumeric()).map(str::to_uppercase));
        }
    }
    for element in &script.elements {
        let missing: Vec<&str> =
            element.text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !printed.contains(&w.to_uppercase())).collect();
        if !missing.is_empty() {
            out.push(format!("{} words of a {:?} are not printed, such as {}", missing.len(), element.kind, missing[0]));
        }
    }
    out
}

/// Scripts with one thing in them too long for a line or a page.
fn scripts() -> Vec<(String, Script)> {
    let mut out: Vec<(String, Vec<Element>)> = Vec::new();
    let dual = |kind: K, text: &str| {
        let mut cue = Element::new(K::Character, "BEN");
        cue.dual = true;
        vec![Element::new(K::Character, "MARA"), Element::new(kind, text), cue, Element::new(K::Dialogue, numbered("right", 30, "."))]
    };
    for (size, count) in [("long", 60), ("very long", 1500)] {
        for (ends, end) in [("sentences", "."), ("no sentences", "")] {
            let text = numbered("word", count, end);
            for kind in [K::SceneHeading, K::Action, K::Transition, K::Shot, K::Centered, K::Lyrics, K::NewAct, K::EndOfAct, K::Character] {
                out.push((format!("{size} {kind:?}, {ends}"), vec![Element::new(kind, &text)]));
            }
            for kind in [K::Dialogue, K::Parenthetical, K::Lyrics] {
                out.push((
                    format!("{size} {kind:?} in a speech, {ends}"),
                    vec![Element::new(K::Character, "MARA"), Element::new(kind, &text), Element::new(K::Dialogue, "End.")],
                ));
                out.push((format!("{size} {kind:?} on the left, {ends}"), dual(kind, &text)));
                let mut swapped = dual(kind, &text);
                let moved = std::mem::replace(&mut swapped[1], Element::new(K::Dialogue, "Short."));
                swapped[3] = moved;
                out.push((format!("{size} {kind:?} on the right, {ends}"), swapped));
            }
            out.push((
                format!("{size} name, {ends}"),
                vec![Element::new(K::Character, &text), Element::new(K::Dialogue, numbered("said", 400, "."))],
            ));
        }
    }
    // Pairs that run over several pages: one side longer, then the other, in lines, sentences and
    // several paragraphs, with names that leave no room to say they are continued.
    for (left, right) in [(300, 80), (80, 300), (300, 300), (40, 300), (250, 249)] {
        for (names, (one, two)) in [("short", ("MARA", "BEN")), ("long", ("THE STATIONMASTER'S ASSISTANT", "THE OTHER STATION MASTER (V.O.)"))] {
            for (how, end) in [("lines", ".\n"), ("sentences", "."), ("no sentences", "")] {
                let mut cue = Element::new(K::Character, two);
                cue.dual = true;
                let said = |word: &str, count: usize| {
                    [
                        Element::new(K::Dialogue, numbered(word, count, end)),
                        Element::new(K::Parenthetical, "(low)"),
                        Element::new(K::Dialogue, numbered(&format!("more{word}"), count / 3, end)),
                    ]
                };
                let pair = [Element::new(K::Character, one)].into_iter().chain(said("left", left)).chain([cue]).chain(said("right", right));
                out.push((format!("a pair of {left} and {right} in {how}, {names} names"), pair.collect()));
            }
        }
    }
    let name = "THE STATIONMASTER'S ELDEST ASSISTANT AND KEEPER OF THE LAMP";
    out.push(("a long name continued".into(), vec![Element::new(K::Character, name), Element::new(K::Dialogue, numbered("said", 900, ".\n"))]));
    for name in ["THE STATIONMASTER'S ELDEST ASSISTANT AND KEEPER (V.O.)", "STATION MASTER (V.O.)"] {
        out.push((format!("{name} speaking"), vec![Element::new(K::Character, name), Element::new(K::Dialogue, "Yes.")]));
        let mut pair = dual(K::Dialogue, "Yes.");
        pair[0].text = name.into();
        out.push((format!("{name} speaking on the left"), pair.clone()));
        pair[0].text = "MARA".into();
        pair[2].text = name.into();
        out.push((format!("{name} speaking on the right"), pair));
    }
    out.into_iter()
        .map(|(name, elements)| {
            let before = [Element::new(K::SceneHeading, "INT. HUT - DAY"), Element::new(K::Action, "Rain.")];
            (name, Script { elements: before.into_iter().chain(elements).chain([Element::new(K::Action, "After.")]).collect(), ..Script::default() })
        })
        .collect()
}

#[test]
fn everything_prints_on_a_page() {
    let mut wrong = Vec::new();
    for spacing in [1, 2] {
        let mut layout = Layout::default();
        for style in [
            &mut layout.action,
            &mut layout.dialogue,
            &mut layout.parenthetical,
            &mut layout.lyrics,
            &mut layout.dual_left.dialogue,
            &mut layout.dual_right.dialogue,
            &mut layout.centered,
            &mut layout.scene_heading,
        ] {
            style.spacing = spacing;
        }
        for (name, script) in scripts() {
            let mut problems = problems(&script, &layout);
            // Locked as they print, the pages stay as they are.
            let before = printed(&script, &layout);
            let mut locked = script.clone();
            lock_pages(&mut locked, &paginate(&script, &layout));
            let after = printed(&locked, &layout);
            if before != after {
                let label = |pages: &[(String, Vec<String>)]| pages.iter().map(|p| p.0.clone()).collect::<Vec<_>>().join(" ");
                let page = before.iter().zip(&after).position(|(a, b)| a != b);
                let line = page.and_then(|p| before[p].1.iter().zip(&after[p].1).find(|(a, b)| a != b));
                problems.push(format!("locked, pages {} are {}; page {page:?} {line:?}", label(&before), label(&after)));
            }
            if !problems.is_empty() {
                wrong.push(format!("{name}, spacing {spacing}: {} problems, such as {}", problems.len(), problems.last().unwrap()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn locked_pages_in_a_long_pair_keep_their_numbers_through_edits() {
    let layout = Layout::default();
    let mut tried = 0;
    for (name, script) in scripts().into_iter().filter(|(name, _)| name.starts_with("a pair")) {
        let mut locked = script.clone();
        lock_pages(&mut locked, &paginate(&script, &layout));
        let labels: Vec<String> = printed(&locked, &layout).into_iter().map(|p| p.0).collect();
        let speeches: Vec<usize> = (0..script.elements.len()).filter(|&i| script.elements[i].kind == K::Dialogue).collect();
        for &at in &speeches {
            // A few words added at the start of each speech in turn, pushing what follows along.
            let mut edited = locked.clone();
            let text = edited.elements[at].text.clone();
            edited.elements[at].set_text(format!("New words here. Newer ones too. {text}"));
            assert_eq!(problems(&edited, &layout), Vec::<String>::new(), "{name}, speech {at} edited");
            let after: Vec<String> = printed(&edited, &layout).into_iter().map(|p| p.0).collect();
            // Every locked number is still there, in order; pages may be added after them.
            let kept: Vec<String> = after.iter().filter(|l| labels.contains(l)).cloned().collect();
            assert_eq!(kept, labels, "{name}, speech {at} edited: {after:?}");
            tried += 1;
        }
    }
    assert!(tried > 50, "{tried}");
}

/// Pages are locked as they print whatever stands before a long pair and wherever its sentences
/// end: short pages before and inside one stay pages of their own.
#[test]
fn short_pages_around_a_long_pair_stay_apart_when_locked() {
    let layout = Layout::default();
    let mut seed = 7u64;
    let mut next = |below: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % below
    };
    let mut wrong = Vec::new();
    for n in 0..300 {
        let mut elements = vec![Element::new(K::SceneHeading, "INT. HUT - DAY")];
        for _ in 0..next(3) {
            elements.push(Element::new(K::Action, numbered("rain", 1 + next(40) as usize, ".")));
        }
        if next(2) == 0 {
            elements.push(Element::new(K::SceneHeading, "EXT. SEA - NIGHT"));
        }
        for side in 0..2 {
            let mut cue = Element::new(K::Character, ["MARA", "BEN"][side]);
            cue.dual = side == 1 && n % 2 != 0;
            elements.push(cue);
            for part in 0..1 + next(3) {
                // Sentences of very different lengths, some longer than a page.
                let text: Vec<String> = (0..1 + next(4))
                    .map(|s| {
                        let words = [3, 20, 120, 260][next(4) as usize] + next(40) as usize;
                        numbered(&format!("s{side}p{part}n{s}w"), words, "") + "."
                    })
                    .collect();
                elements.push(Element::new(K::Dialogue, text.join(" ")));
                if next(3) == 0 {
                    elements.push(Element::new(K::Parenthetical, "(low)"));
                    elements.push(Element::new(K::Dialogue, "Yes."));
                }
            }
        }
        for _ in 0..next(3) {
            elements.push(Element::new(K::SceneHeading, "EXT. SEA - NIGHT"));
            if next(2) == 0 {
                elements.push(Element::new(K::Action, numbered("sea", 1 + next(500) as usize, ".")));
            }
            elements.push(Element::new(K::Transition, "CUT TO:"));
            for dual in [false, true] {
                let mut cue = Element::new(K::Character, "MARA");
                cue.dual = dual && n % 2 == 1;
                let words = 1 + next(600) as usize;
                elements.extend([cue, Element::new(K::Dialogue, numbered("tide", words, if next(2) == 0 { "." } else { "" }))]);
            }
        }
        elements.push(Element::new(K::Action, "After."));
        let script = Script { elements, ..Script::default() };
        let before = printed(&script, &layout);
        let mut locked = script.clone();
        lock_pages(&mut locked, &paginate(&script, &layout));
        let after = printed(&locked, &layout);
        if before != after {
            let label = |pages: &[(String, Vec<String>)]| pages.iter().map(|p| format!("{}({})", p.0, p.1.len())).collect::<Vec<_>>().join(" ");
            wrong.push(format!("script {n}: pages {} are {}", label(&before), label(&after)));
        }
    }
    assert!(wrong.is_empty(), "{} scripts\n{}", wrong.len(), wrong.join("\n"));
}

/// A heading stays above the few lines of a speech that fit below it, wherever on the page.
#[test]
fn a_heading_over_a_speech_that_runs_on_stays_put_when_locked() {
    let layout = Layout::default();
    for lines in 30..56 {
        for first in 8..25 {
            let mut elements: Vec<Element> = (0..lines / 2).map(|_| Element::new(K::Action, "Rain.")).collect();
            if lines % 2 == 1 {
                elements[0].text = numbered("rain", 14, "");
            }
            let said = format!("{}. {}", numbered("first", first, ""), numbered("then", 200, ""));
            elements.extend([Element::new(K::SceneHeading, "EXT. SEA - NIGHT"), Element::new(K::Character, "MARA"), Element::new(K::Dialogue, said)]);
            let script = Script { elements, ..Script::default() };
            let mut locked = script.clone();
            lock_pages(&mut locked, &paginate(&script, &layout));
            assert_eq!(printed(&locked, &layout), printed(&script, &layout), "{lines} lines, a first sentence of {first} words");
        }
    }
}
