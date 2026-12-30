//! Tree helpers shared by the display passes

use std::iter::successors;

use dom_query::NodeRef;

/// Walks `top` in reverse document order, so children come before their parent
/// Nodes matching `is_leaf` are yielded without their children; the current node
/// can be changed or removed during the walk
pub fn walk_backwards<'a>(
    top: NodeRef<'a>,
    is_leaf: impl Fn(&NodeRef<'a>) -> bool,
) -> impl Iterator<Item = NodeRef<'a>> {
    let last_inside = move |mut node: NodeRef<'a>| {
        while !is_leaf(&node)
            && let Some(child) = node.last_child()
        {
            node = child;
        }
        node
    };

    successors(Some(last_inside(top)), move |node| {
        if node.id == top.id {
            return None;
        }
        match node.prev_sibling() {
            Some(prev) => Some(last_inside(prev)),
            None => node.parent(),
        }
    })
}

/// Whether an element only holds or separates text, so is nothing without children
pub fn is_textish(node: &NodeRef) -> bool {
    [
        "body", "p", "div", "hr", "br", "span", "b", "a", "em", "i", "s", "strong",
    ]
    .iter()
    .any(|name| node.has_name(name))
}

/// Whether text is blank or only the dashes that introduce a signature
pub fn is_emptyish(text: &str) -> bool {
    text.trim().bytes().all(|b| b == b'-')
}

#[cfg(test)]
mod tests {
    use dom_query::Document;

    use super::*;

    fn walk(is_leaf: impl Fn(&NodeRef) -> bool) -> Vec<String> {
        let doc = Document::from("<k>j<i>h<g>f</g>e<d>c</d>b</i>a</k>");
        walk_backwards(doc.body().unwrap(), is_leaf)
            .map(|n| n.node_name().unwrap_or_else(|| n.text()).to_string())
            .collect()
    }

    #[test]
    fn walks_depth_first_in_reverse() {
        assert_eq!(
            walk(|_| false),
            [
                "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "body"
            ]
        );
    }

    #[test]
    fn does_not_enter_leaves() {
        assert_eq!(walk(|n| n.has_name("i")), ["a", "i", "j", "k", "body"]);
        assert_eq!(walk(|n| n.has_name("body")), ["body"]);
    }
}
