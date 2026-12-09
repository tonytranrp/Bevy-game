//! Path extraction: every path a file names, from `use` trees (grouped, nested, multi-line)
//! and from qualified paths in code (`crate::scene::x`, `bevy_rapier3d::prelude::Collider`).

use super::lexer::Token;
use super::source::SourceFile;

/// A path named in the source, as segments, with the byte offset where it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedPath {
    pub segments: Vec<String>,
    pub offset: usize,
}

impl NamedPath {
    pub fn first(&self) -> Option<&str> {
        self.segments.first().map(String::as_str)
    }

    pub fn display(&self) -> String {
        self.segments.join("::")
    }
}

/// Every path in a file: expanded `use` trees plus qualified paths outside `use` declarations.
pub fn named_paths(file: &SourceFile) -> Vec<NamedPath> {
    let tokens = &file.tokens;
    let mut paths = Vec::new();
    let mut use_ranges = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].is("use") && is_item_start(tokens, i) {
            let end = use_end(tokens, i + 1);
            let tree = &tokens[i + 1..end];
            let mut expanded = Vec::new();
            expand_use_tree(tree, &[], &mut expanded);
            for (segments, offset) in expanded {
                paths.push(NamedPath { segments, offset });
            }
            use_ranges.push((i, end));
            i = end;
            continue;
        }
        i += 1;
    }
    paths.extend(code_paths(tokens, &use_ranges));
    paths
}

/// `use` is a keyword only at an item / statement start: not after `::` or `.`.
fn is_item_start(tokens: &[Token], index: usize) -> bool {
    index == 0 || !tokens.get(index - 1).is_some_and(|prev| prev.is("::") || prev.is("."))
}

/// Index of the `;` ending a `use` declaration (or the end of the tokens).
fn use_end(tokens: &[Token], start: usize) -> usize {
    let mut depth = 0usize;
    for (i, token) in tokens.iter().enumerate().skip(start) {
        if token.is("{") {
            depth += 1;
        } else if token.is("}") {
            depth = depth.saturating_sub(1);
        } else if token.is(";") && depth == 0 {
            return i;
        }
    }
    tokens.len()
}

/// Expands a use tree (`a::b::{c, d::{e, f}}`, `x as y`, `*`, `self`) into full paths.
/// `prefix` holds the segments seen so far.
fn expand_use_tree(tree: &[Token], prefix: &[String], out: &mut Vec<(Vec<String>, usize)>) {
    // Split the tree on top-level commas first (for the inside of a group).
    for part in split_top_level(tree) {
        expand_single(part, prefix, out);
    }
}

fn split_top_level(tokens: &[Token]) -> Vec<&[Token]> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (i, token) in tokens.iter().enumerate() {
        if token.is("{") {
            depth += 1;
        } else if token.is("}") {
            depth = depth.saturating_sub(1);
        } else if token.is(",") && depth == 0 {
            parts.push(&tokens[start..i]);
            start = i + 1;
        }
    }
    parts.push(&tokens[start..]);
    parts.into_iter().filter(|part| !part.is_empty()).collect()
}

fn expand_single(tree: &[Token], prefix: &[String], out: &mut Vec<(Vec<String>, usize)>) {
    let mut segments = prefix.to_vec();
    let offset = tree.first().map_or(0, |t| t.offset);
    let mut i = 0;
    // A leading `::` (absolute path) adds nothing.
    if tree.first().is_some_and(|t| t.is("::")) {
        i = 1;
    }
    while i < tree.len() {
        let token = &tree[i];
        if token.is("{") {
            // Group: expand the inside with the current segments as prefix.
            let close = matching_close(tree, i).unwrap_or(tree.len());
            let inner = &tree[i + 1..close.min(tree.len())];
            expand_use_tree(inner, &segments, out);
            return;
        }
        if token.is("*") {
            out.push((segments, offset));
            return;
        }
        if token.is("as") {
            break;
        }
        if token.is_ident() {
            if token.is("self") && !segments.is_empty() {
                // `a::{self, b}` names `a` itself.
            } else {
                segments.push(token.text.clone());
            }
        }
        i += 1;
    }
    if !segments.is_empty() {
        out.push((segments, offset));
    }
}

fn matching_close(tokens: &[Token], open_index: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, token) in tokens.iter().enumerate().skip(open_index) {
        if token.is("{") {
            depth += 1;
        } else if token.is("}") {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

/// Qualified paths (`a::b::c`, at least two segments) in code outside `use` declarations.
/// Only paths that start a path count: `x::y` after `::` or `.` is a tail, not a start.
fn code_paths(tokens: &[Token], use_ranges: &[(usize, usize)]) -> Vec<NamedPath> {
    let mut paths = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if use_ranges.iter().any(|&(start, end)| i >= start && i <= end) {
            i += 1;
            continue;
        }
        let token = &tokens[i];
        let starts_path = token.is_ident()
            && tokens.get(i + 1).is_some_and(|t| t.is("::"))
            && !(i > 0 && (tokens[i - 1].is("::") || tokens[i - 1].is(".")));
        let absolute_start = token.is("::")
            && tokens.get(i + 1).is_some_and(Token::is_ident)
            && !(i > 0 && (tokens[i - 1].is_ident() || tokens[i - 1].is(">")));
        if !starts_path && !absolute_start {
            i += 1;
            continue;
        }
        let mut j = if absolute_start { i + 1 } else { i };
        let mut segments = Vec::new();
        let offset = tokens[j].offset;
        while let Some(segment) = tokens.get(j).filter(|t| t.is_ident()) {
            segments.push(segment.text.clone());
            if tokens.get(j + 1).is_some_and(|t| t.is("::")) && tokens.get(j + 2).is_some_and(Token::is_ident) {
                j += 2;
            } else {
                j += 1;
                break;
            }
        }
        if segments.len() >= 2 || (absolute_start && !segments.is_empty()) {
            paths.push(NamedPath { segments, offset });
        }
        i = j.max(i + 1);
    }
    paths
}

/// Resolves `crate::`, `$crate::`, `self::` and `super::` against the module at `module` and
/// returns the absolute path from the crate root, or `None` for paths that do not start with
/// one of those keywords (external crates, local names).
pub fn resolve_crate_path(path: &NamedPath, module: &[String]) -> Option<Vec<String>> {
    let first = path.first()?;
    match first {
        "crate" | "$crate" => Some(path.segments[1..].to_vec()),
        "self" | "super" => {
            let mut base = module.to_vec();
            let mut rest = path.segments.as_slice();
            if rest.first().is_some_and(|s| s == "self") {
                rest = &rest[1..];
            }
            while rest.first().is_some_and(|s| s == "super") {
                base.pop()?;
                rest = &rest[1..];
            }
            base.extend(rest.iter().cloned());
            Some(base)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths_of(text: &str) -> Vec<String> {
        let file = SourceFile::new("src/logic/x.rs", text);
        named_paths(&file).iter().map(NamedPath::display).collect()
    }

    #[test]
    fn simple_use_is_one_path() {
        assert_eq!(paths_of("use crate::sdk::input::CursorLock;"), ["crate::sdk::input::CursorLock"]);
    }

    #[test]
    fn grouped_and_nested_uses_are_expanded() {
        let paths = paths_of("use crate::{sdk::{a, b::C}, events::messages::app as m, utils::*};");
        assert_eq!(paths, ["crate::sdk::a", "crate::sdk::b::C", "crate::events::messages::app", "crate::utils"]);
    }

    #[test]
    fn multi_line_uses_are_expanded() {
        let text = "pub(crate) use crate::{\n    logic::lobby::LobbySlot,\n    // crate::scene::nope\n    scene::ui::Theme,\n};";
        assert_eq!(paths_of(text), ["crate::logic::lobby::LobbySlot", "crate::scene::ui::Theme"]);
    }

    #[test]
    fn self_in_a_group_names_the_parent() {
        assert_eq!(paths_of("use crate::scene::{self, ui};"), ["crate::scene", "crate::scene::ui"]);
    }

    #[test]
    fn qualified_paths_in_code_are_found() {
        let text =
            "fn f() { let x = crate::scene::ui::Theme::default(); bevy_rapier3d::prelude::Collider::ball(1.0); }";
        let paths = paths_of(text);
        assert!(paths.contains(&"crate::scene::ui::Theme::default".to_owned()));
        assert!(paths.contains(&"bevy_rapier3d::prelude::Collider::ball".to_owned()));
    }

    #[test]
    fn path_tails_and_method_calls_are_not_path_starts() {
        let paths = paths_of("fn f() { a::b::c(); x.ron::y(); }");
        assert_eq!(paths, ["a::b::c"]);
    }

    #[test]
    fn absolute_paths_are_found() {
        assert_eq!(paths_of("fn f() { ::serde::de::Error::custom(1); }"), ["serde::de::Error::custom"]);
        assert_eq!(paths_of("use ::ron::from_str;"), ["ron::from_str"]);
    }

    #[test]
    fn paths_in_comments_and_strings_are_ignored() {
        assert!(paths_of("// use crate::scene::x;\nconst S: &str = \"crate::scene::y\";").is_empty());
    }

    #[test]
    fn super_and_self_resolve_against_the_module() {
        let module: Vec<String> = ["logic", "lobby", "tests"].iter().map(|s| (*s).to_owned()).collect();
        let path = |text: &str| NamedPath { segments: text.split("::").map(str::to_owned).collect(), offset: 0 };
        assert_eq!(
            resolve_crate_path(&path("super::LobbySlot"), &module),
            Some(vec!["logic".into(), "lobby".into(), "LobbySlot".into()])
        );
        assert_eq!(
            resolve_crate_path(&path("super::super::super::scene::x"), &module),
            Some(vec!["scene".into(), "x".into()])
        );
        assert_eq!(resolve_crate_path(&path("crate::sdk::x"), &module), Some(vec!["sdk".into(), "x".into()]));
        assert_eq!(resolve_crate_path(&path("self::a"), &module).map(|p| p.len()), Some(4));
        assert_eq!(resolve_crate_path(&path("bevy::prelude"), &module), None);
    }
}
