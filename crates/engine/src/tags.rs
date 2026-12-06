//! Breakdown tagging (decision 31): tag words, or a whole paragraph, as an element of a
//! category; edit, delete and list the elements.

use super::*;
use storyteller_core::breakdown::{BreakdownElement, Tag};

const ID: ParamSpec = param("id", ParamType::String, true, "The element's id, such as e3");

/// The element with `id`, or an error naming it.
fn element_id(s: &Session, p: &Params) -> Result<String, CommandError> {
    let id = string(p, "id")?.trim().to_string();
    if s.script.breakdown.element(&id).is_none() {
        return Err(CommandError::Invalid { name: "id", reason: format!("there is no element {id}") });
    }
    Ok(id)
}

/// An element as JSON, with how many tags in the script name it.
fn element_json(s: &Session, element: &BreakdownElement) -> Value {
    let tags = s.script.elements.iter().flat_map(|e| &e.tags).filter(|t| t.element == element.id).count();
    json!({ "id": element.id, "category": element.category, "name": element.name, "quantity": element.quantity, "tags": tags })
}

/// The scene heading at or before element `index`.
fn heading_of_index(s: &Session, index: usize) -> Option<usize> {
    s.script.elements.iter().take(index + 1).rposition(|e| e.kind == ElementKind::SceneHeading)
}

/// Breakdown tagging.
pub(super) fn tag_commands() -> Vec<Command> {
    use ParamType::*;
    vec![
        Command {
            id: "tag.add",
            label: "Tag As…",
            menu: "",
            shortcut: None,
            params: const {
                &[
                    INDEX,
                    param(
                        "start",
                        Integer,
                        false,
                        "Byte offset where the tagged words start; with end. Omitted: the whole paragraph (on a scene heading, the scene)",
                    ),
                    param("end", Integer, false, "Byte offset where they end"),
                    param("category", String, true, "The category, such as Hand props; a new one is added"),
                    param("name", String, false, "The element's name (default: the tagged words)"),
                ]
            },
            enabled: always,
            run: |s, p| {
                let index = element_index(s, p)?;
                let text = s.script.elements.get(index).map(|e| e.text.clone()).unwrap_or_default();
                let range = match (opt_index(p, "start")?, opt_index(p, "end")?) {
                    (Some(start), Some(end)) => {
                        if start >= end || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
                            return Err(CommandError::Invalid { name: "end", reason: "the words to tag are not in the paragraph".into() });
                        }
                        let from = u32::try_from(inline::printed_before(&text, start)).unwrap_or(u32::MAX);
                        let to = u32::try_from(inline::printed_before(&text, end)).unwrap_or(u32::MAX);
                        (to > from).then_some((from, to))
                    }
                    (None, None) => None,
                    _ => return Err(CommandError::Invalid { name: "end", reason: "give both start and end, or neither".into() }),
                };
                let words = || -> std::string::String {
                    let plain: Vec<char> = inline::plain(&text).chars().collect();
                    range.map(|(from, to)| plain.get(from as usize..to as usize).unwrap_or_default().iter().collect()).unwrap_or_default()
                };
                let name =
                    opt_string(p, "name")?.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| words().trim().to_string());
                if name.is_empty() {
                    return Err(CommandError::Invalid { name: "name", reason: "an element needs a name".into() });
                }
                let category = string(p, "category")?;
                if storyteller_core::breakdown::is_cast(&category) {
                    return Err(CommandError::Invalid { name: "category", reason: "the cast comes from the character cues, not from tags".into() });
                }
                if let Some(heading) = heading_of_index(s, index)
                    && s.script.scene_breakdown(heading).len() >= storyteller_core::breakdown::MAX_PER_SCENE
                {
                    return Err(CommandError::Invalid { name: "index", reason: "the scene has as many elements as it can send".into() });
                }
                s.checkpoint(EditKind::Other);
                let id = s
                    .script
                    .breakdown
                    .find_or_add(&category, &name)
                    .ok_or_else(|| CommandError::Invalid { name: "category", reason: "a category needs a name".into() })?;
                let tag = Tag { element: id.clone(), range };
                if let Some(element) = s.script.elements.get_mut(index)
                    && !element.tags.contains(&tag)
                {
                    element.tags.push(tag);
                }
                Ok(Outcome::value(json!({ "id": id })))
            },
        },
        Command {
            id: "tag.remove",
            label: "Remove Tag",
            menu: "",
            shortcut: None,
            params: const { &[INDEX, ID, param("scene", Bool, false, "Remove its tags from the whole scene the element is in")] },
            enabled: always,
            run: |s, p| {
                let index = element_index(s, p)?;
                let id = string(p, "id")?.trim().to_string();
                let range = if opt_bool(p, "scene")?.unwrap_or(false) {
                    let heading = heading_of_index(s, index).unwrap_or(0);
                    let end = s
                        .script
                        .elements
                        .iter()
                        .enumerate()
                        .skip(heading + 1)
                        .find(|(_, e)| e.kind == ElementKind::SceneHeading)
                        .map_or(s.script.elements.len(), |(i, _)| i);
                    heading..end
                } else {
                    index..index + 1
                };
                let tagged = |e: &Element| e.tags.iter().any(|t| t.element == id);
                if !s.script.elements.get(range.clone()).unwrap_or_default().iter().any(tagged) {
                    return Err(CommandError::Invalid { name: "id", reason: format!("there is no tag for {id} there") });
                }
                s.checkpoint(EditKind::Other);
                for element in s.script.elements.get_mut(range).unwrap_or_default() {
                    element.tags.retain(|t| t.element != id);
                }
                Ok(Outcome::done())
            },
        },
        Command {
            id: "breakdown.edit",
            label: "Edit Element",
            menu: "",
            shortcut: None,
            params: const {
                &[
                    ID,
                    param("name", String, false, "A new name"),
                    param("category", String, false, "A new category"),
                    param("quantity", Integer, false, "How many; 0 or 1 for one"),
                ]
            },
            enabled: always,
            run: |s, p| {
                let id = element_id(s, p)?;
                let current = s.script.breakdown.element(&id).cloned().unwrap_or_else(|| BreakdownElement {
                    id: id.clone(),
                    category: std::string::String::new(),
                    name: std::string::String::new(),
                    quantity: None,
                });
                let name = opt_string(p, "name")?.map(|n| n.trim().to_string()).unwrap_or(current.name.clone());
                let category = opt_string(p, "category")?.map(|c| c.trim().to_string()).unwrap_or(current.category.clone());
                let (Some(name), Some(category)) =
                    (storyteller_core::breakdown::clean_name(&name), storyteller_core::breakdown::clean_name(&category))
                else {
                    return Err(CommandError::Invalid { name: "name", reason: "an element needs a name and a category".into() });
                };
                if storyteller_core::breakdown::is_cast(&category) {
                    return Err(CommandError::Invalid { name: "category", reason: "the cast comes from the character cues, not from tags".into() });
                }
                if s.script.breakdown.find(&category, &name).is_some_and(|other| other.id != id) {
                    return Err(CommandError::Invalid { name: "name", reason: format!("{category} already has {name}") });
                }
                let quantity = match opt_index(p, "quantity")? {
                    Some(q) if q > storyteller_core::breakdown::MAX_QUANTITY as usize => {
                        return Err(CommandError::Invalid {
                            name: "quantity",
                            reason: format!("at most {}", storyteller_core::breakdown::MAX_QUANTITY),
                        });
                    }
                    Some(q) => u32::try_from(q).ok().filter(|q| *q > 1),
                    None => current.quantity,
                };
                s.checkpoint(EditKind::Other);
                let category = s.script.breakdown.ensure_category(&category).unwrap_or(category);
                if let Some(element) = s.script.breakdown.elements.iter_mut().find(|e| e.id == id) {
                    // The id stays, so Method Schedule updates the same element.
                    *element = BreakdownElement { id: id.clone(), category, name, quantity };
                }
                Ok(Outcome::done())
            },
        },
        Command {
            id: "breakdown.delete",
            label: "Delete Element",
            menu: "",
            shortcut: None,
            params: const { &[ID] },
            enabled: always,
            run: |s, p| {
                let id = element_id(s, p)?;
                s.checkpoint(EditKind::Other);
                s.script.breakdown.elements.retain(|e| e.id != id);
                for element in &mut s.script.elements {
                    element.tags.retain(|t| t.element != id);
                }
                Ok(Outcome::done())
            },
        },
        Command {
            id: "breakdown.list",
            label: "Breakdown",
            menu: "",
            shortcut: None,
            params: const { &[param("index", Integer, false, "An element in the scene to list; omitted: every element in the script")] },
            enabled: always,
            run: |s, p| {
                let items: Vec<Value> = match opt_index(p, "index")? {
                    Some(index) => {
                        let heading = heading_of_index(s, index)
                            .ok_or_else(|| CommandError::Invalid { name: "index", reason: "that element is before the first scene".into() })?;
                        s.script.scene_breakdown(heading).into_iter().map(|e| element_json(s, e)).collect()
                    }
                    None => {
                        let mut all: Vec<&BreakdownElement> = s.script.breakdown.elements.iter().collect();
                        all.sort_by_key(|e| s.script.breakdown.category_rank(&e.category));
                        all.into_iter().map(|e| element_json(s, e)).collect()
                    }
                };
                let categories: Vec<Value> = s.script.breakdown.categories().iter().map(|c| json!({ "name": c.name, "color": c.color })).collect();
                Ok(Outcome::value(json!({ "elements": items, "categories": categories })))
            },
        },
    ]
}
