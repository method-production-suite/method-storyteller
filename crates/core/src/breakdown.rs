//! Breakdown tagging (decision 31, docs/research/breakdown-tagging.md): words in the script
//! tagged as elements a production needs (props, wardrobe, background…), each element in a
//! category. The elements are listed once, in [`Breakdown`]; each paragraph holds its own
//! [`Tag`]s, which point at an element by id and cover some of its printed text, or none of it
//! for an element the scene needs that its text never names.

use serde::{Deserialize, Serialize};

/// The categories offered first: Method Schedule's own, in its order, so a schedule built from
/// the script keeps its categories tidy. Cast is not among them: the cast comes from the
/// character cues.
pub const DEFAULT_CATEGORIES: [&str; 18] = [
    "Background",
    "Stand-ins",
    "Stunts",
    "Hand props",
    "Set dressing",
    "Wardrobe",
    "Hair and makeup",
    "Picture vehicles",
    "Animals",
    "Practical effects",
    "Visual effects",
    "Camera",
    "Grip and electric",
    "Sound and music",
    "Special equipment",
    "Extra crew",
    "Safety",
    "Other",
];

/// A colour for each default category, `#RRGGBB`, for the faint underline in the editor.
const DEFAULT_COLOURS: [&str; 18] = [
    "#B8860B", "#8B7D6B", "#B22222", "#2E8B57", "#6B8E23", "#4169E1", "#C71585", "#8B4513", "#556B2F", "#D2691E", "#6A5ACD", "#708090", "#5F9EA0",
    "#9932CC", "#A0522D", "#696969", "#DC143C", "#808080",
];

/// The most elements, and categories, one script keeps.
pub const MAX_BREAKDOWN: usize = 20_000;
/// The longest category or element name, in characters (agreed with Method Schedule).
pub const MAX_NAME: usize = 100;
/// The largest quantity (agreed with Method Schedule).
pub const MAX_QUANTITY: u32 = 9999;
/// The most elements one scene's breakdown sends (agreed with Method Schedule).
pub const MAX_PER_SCENE: usize = 2000;

/// A category or element name as kept: one line (line breaks and tabs become spaces, runs of
/// spaces one), trimmed, at most [`MAX_NAME`] characters. `None` when nothing is left.
pub fn clean_name(name: &str) -> Option<String> {
    let line = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let line: String = line.chars().take(MAX_NAME).collect();
    let line = line.trim_end().to_string();
    (!line.is_empty()).then_some(line)
}

/// Whether an element id is one Method Schedule takes: 1 to 64 of `A-Z a-z 0-9 - _`.
pub fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Whether a category is the cast's: the cast comes from the character cues, not from tags.
pub fn is_cast(category: &str) -> bool {
    category.trim().eq_ignore_ascii_case("cast")
}

/// A category of elements.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub name: String,
    /// `#RRGGBB`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// One thing a production needs: a prop, a costume, twelve fishermen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakdownElement {
    /// Stable for the life of the script: a rename keeps it. Unique within the script.
    pub id: String,
    pub category: String,
    pub name: String,
    /// How many, when more than one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<u32>,
}

/// The script's elements and categories.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Breakdown {
    /// The categories in order. Empty: the defaults ([`Breakdown::categories`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<Category>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<BreakdownElement>,
    /// The last id number handed out, so an id is never given out twice, not even after its
    /// element is deleted (Method Schedule keeps them).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub last_id: u64,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// A tag on a paragraph: an element, and the printed characters it covers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    /// The element's id.
    pub element: String,
    /// `start..end` in the paragraph's printed text; `None` ties the tag to the paragraph (on a
    /// scene heading: the scene) and not to any of its words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<(u32, u32)>,
}

impl Breakdown {
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty() && self.categories.is_empty()
    }

    /// The categories in order: the script's own, or the defaults while it has none.
    pub fn categories(&self) -> Vec<Category> {
        if self.categories.is_empty() {
            DEFAULT_CATEGORIES.iter().zip(DEFAULT_COLOURS).map(|(name, color)| Category { name: (*name).into(), color: Some(color.into()) }).collect()
        } else {
            self.categories.clone()
        }
    }

    /// The element with this id.
    pub fn element(&self, id: &str) -> Option<&BreakdownElement> {
        self.elements.iter().find(|e| e.id == id)
    }

    /// The element named `name` in `category`, both compared without regard to case.
    pub fn find(&self, category: &str, name: &str) -> Option<&BreakdownElement> {
        self.elements.iter().find(|e| e.category.trim().eq_ignore_ascii_case(category.trim()) && e.name.trim().eq_ignore_ascii_case(name.trim()))
    }

    /// The element named `name` in `category`, added (and its category, if new) when there is
    /// none. Returns its id, or `None` when the name or category is blank or the script holds
    /// as many elements as it may.
    pub fn find_or_add(&mut self, category: &str, name: &str) -> Option<String> {
        let (category, name) = (clean_name(category)?, clean_name(name)?);
        let (category, name) = (category.as_str(), name.as_str());
        if let Some(found) = self.find(category, name) {
            return Some(found.id.clone());
        }
        if self.elements.len() >= MAX_BREAKDOWN {
            return None;
        }
        let category = self.ensure_category(category)?;
        let id = self.take_id();
        self.elements.push(BreakdownElement { id: id.clone(), category, name: name.to_string(), quantity: None });
        Some(id)
    }

    /// The category's name as the script spells it, adding it after the others when new. The
    /// defaults become the script's own list the first time one is added.
    pub fn ensure_category(&mut self, name: &str) -> Option<String> {
        let name = clean_name(name)?;
        let name = name.as_str();
        let mut categories = self.categories();
        if let Some(found) = categories.iter().find(|c| c.name.eq_ignore_ascii_case(name)) {
            return Some(found.name.clone());
        }
        if categories.len() >= MAX_BREAKDOWN {
            return None;
        }
        categories.push(Category { name: name.to_string(), color: None });
        self.categories = categories;
        Some(name.to_string())
    }

    /// An id never given out before: `e1`, `e2`, … past both the last one handed out and the
    /// highest in use.
    fn take_id(&mut self) -> String {
        let highest = self.elements.iter().filter_map(|e| e.id.strip_prefix('e').and_then(|n| n.parse::<u64>().ok())).max().unwrap_or(0);
        self.last_id = self.last_id.max(highest).saturating_add(1);
        format!("e{}", self.last_id)
    }

    /// Gives every element whose id is not [`valid_id`] (a file edited by hand) a fresh one, and
    /// returns the changes, old id to new, for the tags that name them.
    pub fn renew_invalid_ids(&mut self) -> Vec<(String, String)> {
        let bad: Vec<String> = self.elements.iter().filter(|e| !valid_id(&e.id)).map(|e| e.id.clone()).collect();
        let mut changes = Vec::new();
        for old in bad {
            let new = self.take_id();
            if let Some(element) = self.elements.iter_mut().find(|e| e.id == old) {
                element.id = new.clone();
            }
            changes.push((old, new));
        }
        changes
    }

    /// Where a category sits in the order, for sorting; unknown ones go last.
    pub fn category_rank(&self, name: &str) -> usize {
        self.categories().iter().position(|c| c.name.eq_ignore_ascii_case(name)).unwrap_or(usize::MAX)
    }

    /// A category's colour, `#RRGGBB`.
    pub fn colour_of(&self, category: &str) -> Option<String> {
        self.categories().into_iter().find(|c| c.name.eq_ignore_ascii_case(category)).and_then(|c| c.color)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn elements_are_found_without_regard_to_case_and_keep_their_ids() {
        let mut breakdown = Breakdown::default();
        let lamp = breakdown.find_or_add("hand props", "Lantern").unwrap();
        assert_eq!(lamp, "e1");
        assert_eq!(breakdown.elements[0].category, "Hand props", "the category as the list spells it");
        assert_eq!(breakdown.find_or_add("HAND PROPS", " lantern ").unwrap(), "e1");
        assert_eq!(breakdown.find_or_add("Wardrobe", "Oilskin coat").unwrap(), "e2");
        assert!(breakdown.categories.is_empty(), "the defaults stay implicit until one is added");
        assert_eq!(breakdown.find_or_add("Drones", "Survey drone").unwrap(), "e3");
        assert_eq!(breakdown.categories.len(), DEFAULT_CATEGORIES.len() + 1);
        assert_eq!(breakdown.category_rank("drones"), DEFAULT_CATEGORIES.len());
        assert_eq!(breakdown.find_or_add(" ", "x"), None);
        let long = "y".repeat(150);
        let id = breakdown.find_or_add("Hand\nprops", &format!("  a\tlong\n {long}")).unwrap();
        let element = breakdown.element(&id).unwrap();
        assert_eq!(element.category, "Hand props", "one line");
        assert!(element.name.starts_with("a long y") && element.name.chars().count() == MAX_NAME);
        assert!(is_cast(" CAST ") && !is_cast("Cast members"));
        breakdown.elements.retain(|e| e.id != "e3");
        assert_eq!(breakdown.find_or_add("Animals", "Dog").unwrap(), "e5", "a deleted element's id is never given out again");
    }
}
