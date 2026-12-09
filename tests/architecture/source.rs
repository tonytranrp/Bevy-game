//! The source model the rules run on: every `.rs` file under `src/` with its layer, module
//! path, stripped code, tokens, test-only regions and inline module ranges.

use std::path::{Path, PathBuf};

use super::lexer::{Token, line_of, strip_comments_and_strings, tokenize};

/// The five layers, bottom to top. A layer may import itself and every layer below it.
pub const LAYERS: [&str; 5] = ["utils", "sdk", "events", "logic", "scene"];

/// Rank of a layer name (0 = utils), or `None` if the name is not a layer.
pub fn layer_rank(name: &str) -> Option<usize> {
    LAYERS.iter().position(|&layer| layer == name)
}

/// One source file.
#[derive(Debug, Clone)]
pub struct SourceFile {
    /// Path relative to the repository root with `/` separators, e.g. `src/logic/lobby/mod.rs`.
    pub rel_path: String,
    /// Module path from the crate root, e.g. `["logic", "lobby"]` (empty for `main.rs`).
    pub module: Vec<String>,
    /// The original text.
    pub text: String,
    /// Tokens of `code`.
    pub tokens: Vec<Token>,
    /// True when the whole file only compiles in tests (declared under `#[cfg(test)]`).
    pub test_only: bool,
    /// Byte ranges of items marked `#[cfg(test)]` inside the file.
    pub test_ranges: Vec<(usize, usize)>,
    /// Inline modules: (name, byte range of the body).
    pub inline_mods: Vec<(String, usize, usize)>,
}

impl SourceFile {
    /// Builds a file from its repository-relative path and text. `test_only` is decided later
    /// from the declarations of the parent modules.
    pub fn new(rel_path: &str, text: &str) -> Self {
        let code = strip_comments_and_strings(text);
        let tokens = tokenize(&code);
        let test_ranges = cfg_test_item_ranges(&tokens);
        let inline_mods = inline_module_ranges(&tokens);
        Self {
            rel_path: rel_path.to_owned(),
            module: module_path_of(rel_path),
            text: text.to_owned(),
            tokens,
            test_only: false,
            test_ranges,
            inline_mods,
        }
    }

    /// The layer this file belongs to (`None` for `src/main.rs`).
    pub fn layer(&self) -> Option<&str> {
        self.module.first().map(String::as_str).filter(|name| layer_rank(name).is_some())
    }

    /// True when the byte offset is test-only code.
    pub fn is_test_at(&self, offset: usize) -> bool {
        self.test_only || self.test_ranges.iter().any(|&(start, end)| offset >= start && offset < end)
    }

    /// The module path at a byte offset, including inline modules (`mod tests { .. }`).
    pub fn module_at(&self, offset: usize) -> Vec<String> {
        let mut module = self.module.clone();
        let mut enclosing: Vec<&(String, usize, usize)> =
            self.inline_mods.iter().filter(|(_, start, end)| offset >= *start && offset < *end).collect();
        enclosing.sort_by_key(|(_, start, _)| *start);
        module.extend(enclosing.into_iter().map(|(name, _, _)| name.clone()));
        module
    }

    pub fn line(&self, offset: usize) -> usize {
        line_of(&self.text, offset)
    }

    /// Lines of the file, or zero for a test-only file (declared under `#[cfg(test)]`).
    pub fn counted_lines(&self) -> usize {
        if self.test_only { 0 } else { self.text.lines().count() }
    }

    /// Names of child modules declared with `mod name;` under `#[cfg(test)]`.
    pub fn test_only_child_modules(&self) -> Vec<String> {
        let mut names = Vec::new();
        for (i, token) in self.tokens.iter().enumerate() {
            if !token.is("mod") {
                continue;
            }
            let (Some(name), Some(end)) = (self.tokens.get(i + 1), self.tokens.get(i + 2)) else {
                continue;
            };
            if end.is(";") && name.is_ident() && self.is_test_at(token.offset) {
                names.push(name.text.clone());
            }
        }
        names
    }
}

/// `src/a/b/mod.rs` -> `[a, b]`, `src/a/b/c.rs` -> `[a, b, c]`, `src/main.rs` -> `[]`.
pub fn module_path_of(rel_path: &str) -> Vec<String> {
    let inner = rel_path.strip_prefix("src/").unwrap_or(rel_path);
    let inner = inner.strip_suffix(".rs").unwrap_or(inner);
    let mut parts: Vec<String> = inner.split('/').map(str::to_owned).collect();
    if parts.last().is_some_and(|last| last == "mod" || last == "main") {
        parts.pop();
    }
    parts
}

/// Index of the token after the attribute list that ends just before `index`, walking
/// backwards over `#[...]`, `pub`, `pub(...)`. Returns the token indices of the attributes'
/// `#` signs.
fn attributes_before(tokens: &[Token], index: usize) -> Vec<usize> {
    let mut attrs = Vec::new();
    let mut i = index;
    loop {
        if i == 0 {
            return attrs;
        }
        let prev = &tokens[i - 1];
        if prev.is("pub") || prev.is("unsafe") || prev.is("async") || prev.is("const") || prev.is("extern") {
            i -= 1;
            continue;
        }
        if prev.is(")") {
            // `pub(crate)` / `pub(super)` / `pub(in path)`.
            let Some(open) = matching_open(tokens, i - 1, "(", ")") else { return attrs };
            if open > 0 && tokens[open - 1].is("pub") {
                i = open - 1;
                continue;
            }
            return attrs;
        }
        if prev.is("]") {
            let Some(open) = matching_open(tokens, i - 1, "[", "]") else { return attrs };
            if open > 0 && tokens[open - 1].is("#") {
                attrs.push(open - 1);
                i = open - 1;
                continue;
            }
            return attrs;
        }
        return attrs;
    }
}

fn matching_open(tokens: &[Token], close_index: usize, open: &str, close: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = close_index;
    loop {
        let token = tokens.get(i)?;
        if token.is(close) {
            depth += 1;
        } else if token.is(open) {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(i);
            }
        }
        if i == 0 {
            return None;
        }
        i -= 1;
    }
}

/// The attribute text (inside `#[...]`) starting at the `#` token, without whitespace.
pub fn attribute_text(tokens: &[Token], hash_index: usize) -> String {
    let mut depth = 0usize;
    let mut text = String::new();
    for token in tokens.iter().skip(hash_index + 1) {
        if token.is("[") {
            depth += 1;
            if depth == 1 {
                continue;
            }
        }
        if token.is("]") {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                break;
            }
        }
        text.push_str(&token.text);
    }
    text
}

/// The token index just past the end of the item starting at `start` (an item ends at a `;` at
/// depth 0 or at the `}` closing its first top-level `{`).
pub fn item_end(tokens: &[Token], start: usize) -> usize {
    let mut depth = 0isize;
    for (i, token) in tokens.iter().enumerate().skip(start) {
        match token.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" => depth = depth.saturating_sub(1),
            "}" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i + 1;
                }
            }
            ";" if depth == 0 => return i + 1,
            _ => {}
        }
    }
    tokens.len()
}

/// True for a `cfg` attribute that only holds in test builds: `cfg(test)` or `cfg(all(.., test, ..))`.
pub fn is_test_cfg(attribute: &str) -> bool {
    if attribute == "cfg(test)" {
        return true;
    }
    let Some(inner) = attribute.strip_prefix("cfg(all(").and_then(|rest| rest.strip_suffix("))")) else {
        return false;
    };
    // Top-level arguments of `all(..)`.
    let mut depth = 0usize;
    let mut start = 0;
    let mut args = Vec::new();
    for (i, c) in inner.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                args.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(&inner[start..]);
    args.contains(&"test")
}

/// Byte ranges of every item carrying a test-only `cfg` (see [`is_test_cfg`]): functions, impls,
/// modules, uses.
fn cfg_test_item_ranges(tokens: &[Token]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let is_cfg_test = tokens[i].is("#")
            && tokens.get(i + 1).is_some_and(|t| t.is("["))
            && is_test_cfg(&attribute_text(tokens, i));
        if !is_cfg_test {
            i += 1;
            continue;
        }
        // Skip the attribute itself and any further attributes, then find the item's end.
        let mut j = i;
        while tokens.get(j).is_some_and(|t| t.is("#")) {
            let mut depth = 0usize;
            let mut k = j + 1;
            while let Some(token) = tokens.get(k) {
                if token.is("[") {
                    depth += 1;
                } else if token.is("]") {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
                k += 1;
            }
            j = k + 1;
        }
        let end = item_end(tokens, j);
        let start_offset = tokens[i].offset;
        let end_offset = tokens.get(end.saturating_sub(1)).map_or(start_offset, |t| t.offset + t.text.len());
        ranges.push((start_offset, end_offset));
        i = end.max(i + 1);
    }
    ranges
}

/// Inline modules `mod name { ... }`: name and byte range of the braces.
fn inline_module_ranges(tokens: &[Token]) -> Vec<(String, usize, usize)> {
    let mut mods = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if !token.is("mod") {
            continue;
        }
        let (Some(name), Some(open)) = (tokens.get(i + 1), tokens.get(i + 2)) else { continue };
        if !name.is_ident() || !open.is("{") {
            continue;
        }
        let end = item_end(tokens, i + 2);
        let end_offset = tokens.get(end.saturating_sub(1)).map_or(open.offset, |t| t.offset + 1);
        mods.push((name.text.clone(), open.offset, end_offset));
    }
    mods
}

/// Attribute texts right before token `index`.
pub fn attribute_texts_before(tokens: &[Token], index: usize) -> Vec<(usize, String)> {
    attributes_before(tokens, index).into_iter().map(|hash| (hash, attribute_text(tokens, hash))).collect()
}

/// Reads every `.rs` file under `<root>/src`, sorted by path, and marks test-only files.
pub fn load_tree(root: &Path) -> std::io::Result<Vec<SourceFile>> {
    let mut paths = Vec::new();
    collect_rs_files(&root.join("src"), &mut paths)?;
    paths.sort();
    let mut files = Vec::new();
    for path in paths {
        let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(&path)?;
        files.push(SourceFile::new(&rel, &text));
    }
    mark_test_only(&mut files);
    Ok(files)
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_rs_files(&path, out)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
    Ok(())
}

/// Every directory under `<root>/src` (not `src` itself), relative, with `/` separators.
pub fn source_dirs(root: &Path) -> std::io::Result<Vec<String>> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                out.push(path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/"));
                walk(&path, root, out)?;
            }
        }
        Ok(())
    }
    let mut dirs = Vec::new();
    walk(&root.join("src"), root, &mut dirs)?;
    dirs.sort();
    Ok(dirs)
}

/// Marks files declared (directly or through a parent) with `#[cfg(test)] mod name;`.
pub fn mark_test_only(files: &mut [SourceFile]) {
    loop {
        let mut test_modules: Vec<Vec<String>> = Vec::new();
        for file in files.iter() {
            if file.test_only {
                // Every child of a test-only module is test-only too.
                test_modules.push(file.module.clone());
            }
            for child in file.test_only_child_modules() {
                let mut module = file.module.clone();
                module.push(child);
                test_modules.push(module);
            }
        }
        let mut changed = false;
        for file in files.iter_mut() {
            if file.test_only {
                continue;
            }
            let inside_test = test_modules.iter().any(|test| !test.is_empty() && file.module.starts_with(test));
            if inside_test {
                file.test_only = true;
                changed = true;
            }
        }
        if !changed {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_paths_follow_the_file_layout() {
        assert_eq!(module_path_of("src/main.rs"), Vec::<String>::new());
        assert_eq!(module_path_of("src/logic/mod.rs"), ["logic"]);
        assert_eq!(module_path_of("src/logic/lobby/mod.rs"), ["logic", "lobby"]);
        assert_eq!(module_path_of("src/sdk/input/cursor.rs"), ["sdk", "input", "cursor"]);
    }

    #[test]
    fn layer_comes_from_the_first_folder() {
        assert_eq!(SourceFile::new("src/scene/ui/mod.rs", "").layer(), Some("scene"));
        assert_eq!(SourceFile::new("src/main.rs", "").layer(), None);
    }

    #[test]
    fn cfg_test_modules_and_functions_are_test_ranges() {
        let text = "fn real() {}\n#[cfg(test)]\nmod tests {\n    fn t() { let x = { 1 }; }\n}\n\
                    #[cfg(test)]\nfn helper() {}\nfn also_real() {}\n";
        let file = SourceFile::new("src/sdk/x.rs", text);
        assert_eq!(file.test_ranges.len(), 2);
        assert!(!file.is_test_at(text.find("real").unwrap()));
        assert!(file.is_test_at(text.find("fn t()").unwrap()));
        assert!(file.is_test_at(text.find("helper").unwrap()));
        assert!(!file.is_test_at(text.find("also_real").unwrap()));
    }

    #[test]
    fn cfg_all_with_test_is_test_only() {
        assert!(is_test_cfg("cfg(test)"));
        assert!(is_test_cfg("cfg(all(test,feature=\"dev\"))"));
        assert!(is_test_cfg("cfg(all(not(windows),test))"));
        assert!(!is_test_cfg("cfg(any(test,feature=\"dev\"))"));
        assert!(!is_test_cfg("cfg(all(not(test),unix))"));
        assert!(!is_test_cfg("cfg(not(test))"));
        let text = "#[cfg(all(test, feature = \"dev\"))]
mod dev_tests {
    fn t() {}
}
";
        assert_eq!(SourceFile::new("src/sdk/x.rs", text).test_ranges.len(), 1);
    }

    #[test]
    fn cfg_any_test_is_not_test_only() {
        let text = "#[cfg(any(test, feature = \"dev\"))]\nfn dev_and_test() {}\n";
        let file = SourceFile::new("src/sdk/x.rs", text);
        assert!(file.test_ranges.is_empty());
    }

    #[test]
    fn test_only_child_modules_are_found_through_other_attributes() {
        let text = "pub mod a;\n#[cfg(test)]\nmod tests;\n#[cfg(test)]\n#[path = \"x.rs\"]\npub(crate) mod support;\n";
        let file = SourceFile::new("src/logic/world/mod.rs", text);
        assert_eq!(file.test_only_child_modules(), ["tests", "support"]);
    }

    #[test]
    fn mark_test_only_follows_declarations_recursively() {
        let mut files = vec![
            SourceFile::new("src/logic/mod.rs", "pub mod world;\n"),
            SourceFile::new("src/logic/world/mod.rs", "pub mod travel;\n#[cfg(test)]\nmod tests;\n"),
            SourceFile::new("src/logic/world/travel.rs", ""),
            SourceFile::new("src/logic/world/tests/mod.rs", "mod deep;\n"),
            SourceFile::new("src/logic/world/tests/deep.rs", ""),
        ];
        mark_test_only(&mut files);
        let flags: Vec<bool> = files.iter().map(|f| f.test_only).collect();
        assert_eq!(flags, [false, false, false, true, true]);
    }

    #[test]
    fn module_at_includes_inline_modules() {
        let text = "fn a() {}\nmod tests {\n    mod inner {\n        fn b() {}\n    }\n}\n";
        let file = SourceFile::new("src/sdk/input/cursor.rs", text);
        assert_eq!(file.module_at(text.find("fn a").unwrap()), ["sdk", "input", "cursor"]);
        assert_eq!(file.module_at(text.find("fn b").unwrap()), ["sdk", "input", "cursor", "tests", "inner"]);
    }
}
