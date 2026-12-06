#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

//! Everything prints: every word of a script is on some page, inside the page's body, however
//! long the paragraph, the name or the speech it is in.

use storyteller_core::layout::Layout;
use storyteller_core::paginate::{LineRole, paginate};
use storyteller_core::{Element, ElementKind as K, Script};

fn numbered(word: &str, count: usize, end: &str) -> String {
    (0..count).map(|n| format!("{word}{n}{end}")).collect::<Vec<_>>().join(" ")
}

/// What is wrong with how `script` prints: words on no page, and lines outside the body.
fn problems(script: &Script, layout: &Layout) -> Vec<String> {
    let pages = paginate(script, layout);
    let bottom = layout.body_top + layout.lines_per_page;
    let mut out = Vec::new();
    let mut printed = std::collections::HashSet::new();
    for page in &pages.pages {
        for line in &page.lines {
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
            let problems = problems(&script, &layout);
            if !problems.is_empty() {
                wrong.push(format!("{name}, spacing {spacing}: {} problems, such as {}", problems.len(), problems.last().unwrap()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
