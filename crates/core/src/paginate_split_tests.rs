#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

//! The page break in a long paragraph or speech is found without trying every sentence. These
//! tests hold it to the plain way of finding it, which does try them all.

use super::*;

/// Split an action block between sentences, at least two lines on each side, the first part
/// fitting in `avail` lines.
fn plain_split_block(block: &Block, avail: u16) -> Option<(Block, Block)> {
    if !block.splittable {
        return None;
    }
    for (end, start) in wrap::sentence_breaks(&block.source).into_iter().rev() {
        let top = block.with_source(block.source.get(..end).unwrap_or(&[]).to_vec());
        if top.height() > avail || top.height() < 2 {
            continue;
        }
        let mut rest = block.rest_from(start);
        // Final Draft counts the lines left over in the paragraph as laid out, not re-wrapped.
        if rest.height() < 2 || block.height().saturating_sub(top.height()) < 2 {
            continue;
        }
        rest.space_before = 0;
        return Some((top, rest));
    }
    None
}

/// Split a speech between sentences or between its parts. Each side keeps at least
/// `min_lines` content lines, the top never ends with a parenthetical, and the top (with its
/// cue and `(MORE)`) fits in `avail` lines. The split keeping the most lines on top wins.
fn plain_split_speech(speech: &Speech, avail: u16, min_lines: u16, at_top: bool) -> Option<(Speech, Speech)> {
    let mut best: Option<(u16, Speech, Speech)> = None;
    let mut consider = |top: Speech, rest: Speech| {
        let top_lines = top.content();
        // Final Draft lets a parenthetical end the top and counts it as a line.
        let valid = top_lines >= min_lines && rest.content() >= min_lines && top.body_height(at_top) <= avail;
        // On a tie the later split wins: it keeps more text on top (Final Draft does the same).
        if valid && best.as_ref().is_none_or(|(lines, _, _)| top_lines >= *lines) {
            best = Some((top_lines, top, rest));
        }
    };
    for (index, part) in speech.parts.iter().enumerate() {
        if index > 0 {
            let (top, rest) = speech_halves(speech, index, None);
            consider(top, rest);
        }
        if part.splittable {
            for split in wrap::sentence_breaks(&part.source) {
                let (top, rest) = speech_halves(speech, index, Some(split));
                // Inside a paragraph, at least two of its lines stay on top, and at least two
                // lines are left over counting the paragraph as laid out, not re-wrapped.
                let top_piece = top.parts.get(index).map_or(0, Block::height);
                let later: u16 = speech.parts.get(index + 1..).unwrap_or(&[]).iter().map(Block::height).fold(0, u16::saturating_add);
                let leftover = part.height().saturating_sub(top_piece).saturating_add(later);
                if top_piece >= min_lines && leftover >= min_lines {
                    consider(top, rest);
                }
            }
        }
    }
    best.map(|(_, top, rest)| (top, rest))
}

fn rng(mut seed: u64) -> impl FnMut(usize) -> usize {
    move |n| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n.max(1) as u64) as usize
    }
}

/// Invented prose: words, hyphens, dashes, sentence ends and hard line breaks.
fn prose(words: usize, next: &mut impl FnMut(usize) -> usize) -> Vec<StyledChar> {
    const WORDS: [&str; 12] = [
        "a",
        "rain",
        "the",
        "lantern",
        "half-light",
        "radio-mast-keeper",
        "well--",
        "he",
        "stationmaster's",
        "up",
        "--",
        "unquestionably-longer-than-most",
    ];
    const ENDS: [&str; 10] = [" ", " ", " ", " ", ". ", "? ", "...\" ", "\n", "  ", "-- "];
    let mut text = String::new();
    for _ in 0..words {
        text.push_str(WORDS[next(WORDS.len())]);
        text.push_str(ENDS[next(ENDS.len())]);
    }
    wrap::unstyled(&text)
}

fn block(kind: ElementKind, words: usize, splittable: bool, next: &mut impl FnMut(usize) -> usize) -> Block {
    let mut style = Layout::default().style(kind);
    style.spacing = [1, 1, 1, 2][next(4)];
    Block::new(0, kind, style, prose(words, next), splittable)
}

type Seen = (Vec<Vec<char>>, u32, u16);

fn seen(block: &Block) -> Seen {
    (block.lines.iter().map(|l| l.chars.iter().map(|c| c.c).collect()).collect(), block.from, block.space_before)
}

#[test]
fn paragraphs_break_where_trying_every_sentence_breaks_them() {
    let mut next = rng(0x5eed_b10c);
    let mut split = 0;
    for _ in 0..4000 {
        let words = 1 + next(160);
        let block = block(ElementKind::Action, words, next(20) > 0, &mut next);
        let avail = next(58) as u16;
        let sides = |split: Option<(Block, Block)>| split.map(|(top, rest)| (seen(&top), seen(&rest)));
        let found = sides(split_block(&block, avail));
        split += usize::from(found.is_some());
        assert_eq!(found, sides(plain_split_block(&block, avail)), "{avail} lines for {:?}", seen(&block));
    }
    assert!(split > 500, "{split}");
}

#[test]
fn speeches_break_where_trying_every_sentence_breaks_them() {
    let mut next = rng(0x5eed_5a1d);
    let mut split = 0;
    for _ in 0..4000 {
        let mut parts = Vec::new();
        for _ in 0..1 + next(5) {
            parts.push(if next(4) == 0 {
                let words = 1 + next(8);
                block(ElementKind::Parenthetical, words, false, &mut next)
            } else {
                let words = 1 + next(60);
                block(ElementKind::Dialogue, words, true, &mut next)
            });
        }
        let cue = block(ElementKind::Character, 1, false, &mut next);
        let speech = Speech { contd_cue: cue.clone().into(), cue, parts, contd: next(2) == 0, more: false };
        let (avail, min, at_top) = (next(58) as u16, 1 + next(2) as u16, next(2) == 0);
        let side = |s: Speech| (s.parts.iter().map(seen).collect::<Vec<_>>(), s.contd, s.more);
        let sides = |split: Option<(Speech, Speech)>| split.map(|(top, rest)| (side(top), side(rest)));
        let found = sides(split_speech(&speech, avail, min, at_top));
        split += usize::from(found.is_some());
        assert_eq!(
            found,
            sides(plain_split_speech(&speech, avail, min, at_top)),
            "{avail} lines, {min} a side, at top {at_top}, for {:?}",
            side(speech.clone())
        );
    }
    assert!(split > 500, "{split}");
}

#[test]
fn the_places_that_fit_are_counted() {
    for len in 0..40usize {
        let breaks: Vec<(usize, usize)> = (1..=len).map(|n| (n, n)).collect();
        for most in 0..=len + 1 {
            assert_eq!(fitting(&breaks, |end| end <= most), most.min(len));
        }
    }
}

#[test]
fn a_very_long_paragraph_or_speech_paginates_quickly() {
    let started = std::time::Instant::now();
    let lines = "The rain keeps on.\n".repeat(6000);
    for kind in [ElementKind::Action, ElementKind::Dialogue] {
        let mut script = Script::default();
        if kind == ElementKind::Dialogue {
            script.elements.push(crate::Element::new(ElementKind::Character, "MARA"));
        }
        script.elements.push(crate::Element::new(kind, lines.trim_end()));
        assert!(paginate(&script, &Layout::default()).page_count() > 100);
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(20), "{:?}", started.elapsed());
}
