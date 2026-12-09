//! A tiny Rust lexer for the architecture rules: blanks comments and string / char literal
//! contents (keeping every newline and byte offset, so line numbers stay right), and splits
//! the remaining code into tokens. Not a full Rust parser: it only needs to be exact about
//! what is code and what is text, and about brace nesting.

/// One code token with its byte offset in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub text: String,
    pub offset: usize,
}

impl Token {
    pub fn is(&self, text: &str) -> bool {
        self.text == text
    }

    pub fn is_ident(&self) -> bool {
        self.text.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
    }
}

/// Replaces comments and the contents of string, byte-string, raw-string and char literals with
/// spaces. Newlines are kept everywhere so byte offsets and line numbers match the original.
/// Quotes stay, so `"..."` becomes `"   "`.
pub fn strip_comments_and_strings(source: &str) -> String {
    let mut stripper = Stripper { chars: source.chars().collect(), out: String::with_capacity(source.len()), i: 0 };
    while let Some(c) = stripper.at(0) {
        let handled = stripper.line_comment()
            || stripper.block_comment()
            || stripper.raw_string()
            || stripper.quoted('"')
            || stripper.char_literal();
        if !handled {
            stripper.out.push(c);
            stripper.i += 1;
        }
    }
    stripper.out
}

/// Cursor state of [`strip_comments_and_strings`]. Each method handles one construct at the
/// cursor and returns false (consuming nothing) when the cursor is not on it.
struct Stripper {
    chars: Vec<char>,
    out: String,
    i: usize,
}

impl Stripper {
    fn at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.i + offset).copied()
    }

    /// Blanks the char at the cursor (same UTF-8 width, newlines kept) and advances.
    fn skip_blank(&mut self) {
        if let Some(c) = self.at(0) {
            let blank = if c == '\n' { '\n' } else { ' ' };
            for _ in 0..c.len_utf8() {
                self.out.push(blank);
            }
        }
        self.i += 1;
    }

    /// Copies the char at the cursor unchanged and advances.
    fn keep(&mut self) {
        if let Some(c) = self.at(0) {
            self.out.push(c);
        }
        self.i += 1;
    }

    /// Line comment (includes doc comments).
    fn line_comment(&mut self) -> bool {
        if !(self.at(0) == Some('/') && self.at(1) == Some('/')) {
            return false;
        }
        while self.at(0).is_some_and(|c| c != '\n') {
            self.skip_blank();
        }
        true
    }

    /// Block comment, nested.
    fn block_comment(&mut self) -> bool {
        if !(self.at(0) == Some('/') && self.at(1) == Some('*')) {
            return false;
        }
        let mut depth = 0usize;
        while self.at(0).is_some() {
            let opens = self.at(0) == Some('/') && self.at(1) == Some('*');
            let closes = self.at(0) == Some('*') && self.at(1) == Some('/');
            if opens || closes {
                self.skip_blank();
                self.skip_blank();
                if opens {
                    depth += 1;
                } else {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
                continue;
            }
            self.skip_blank();
        }
        true
    }

    /// Raw string: `r".."`, `r#".."#`, `br#".."#`, `cr#".."#`. (`r#ident` is a raw identifier.)
    fn raw_string(&mut self) -> bool {
        let prev_is_ident = self.i > 0 && self.chars.get(self.i - 1).is_some_and(|&c| is_ident_char(c));
        let first = self.at(0);
        let prefixed = matches!(first, Some('b' | 'c')) && self.at(1) == Some('r');
        if prev_is_ident || !(first == Some('r') || prefixed) {
            return false;
        }
        let start = if prefixed { 2 } else { 1 };
        let mut quote = start;
        while self.at(quote) == Some('#') {
            quote += 1;
        }
        if self.at(quote) != Some('"') {
            return false;
        }
        let hashes = quote - start;
        for _ in 0..=quote {
            self.keep();
        }
        while self.at(0).is_some() {
            if self.at(0) == Some('"') && (0..hashes).all(|k| self.at(1 + k) == Some('#')) {
                for _ in 0..=hashes {
                    self.keep();
                }
                break;
            }
            self.skip_blank();
        }
        true
    }

    /// A literal delimited by `quote` with backslash escapes (normal / byte strings, escaped chars).
    fn quoted(&mut self, quote: char) -> bool {
        if self.at(0) != Some(quote) {
            return false;
        }
        self.keep();
        while let Some(c) = self.at(0) {
            if c == '\\' {
                self.skip_blank();
                self.skip_blank();
                continue;
            }
            if c == quote {
                self.keep();
                break;
            }
            self.skip_blank();
        }
        true
    }

    /// Char literal vs lifetime / label: `'x'`, `'\n'`, `'\u{..}'` are literals; `'a` (no closing
    /// quote right after one char) is a lifetime and stays code.
    fn char_literal(&mut self) -> bool {
        if self.at(0) != Some('\'') {
            return false;
        }
        if self.at(1) == Some('\\') {
            return self.quoted('\'');
        }
        if self.at(2) != Some('\'') {
            return false;
        }
        self.keep();
        self.skip_blank();
        self.keep();
        true
    }
}

/// True for characters that can continue an identifier.
pub fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Splits stripped code into identifiers (including `$crate`, lifetimes), `::` and single
/// punctuation characters. Whitespace separates tokens and is dropped.
pub fn tokenize(code: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let bytes: Vec<(usize, char)> = code.char_indices().collect();
    let mut i = 0;
    while i < bytes.len() {
        let (offset, c) = bytes[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if is_ident_char(c) || c == '$' {
            let start = i;
            i += 1;
            while i < bytes.len() && is_ident_char(bytes[i].1) {
                i += 1;
            }
            let text: String = bytes[start..i].iter().map(|&(_, ch)| ch).collect();
            tokens.push(Token { text, offset });
            continue;
        }
        if c == ':' && bytes.get(i + 1).map(|&(_, ch)| ch) == Some(':') {
            tokens.push(Token { text: "::".to_owned(), offset });
            i += 2;
            continue;
        }
        tokens.push(Token { text: c.to_string(), offset });
        i += 1;
    }
    tokens
}

/// 1-based line number of a byte offset.
pub fn line_of(text: &str, offset: usize) -> usize {
    text.as_bytes().iter().take(offset).filter(|&&b| b == b'\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_are_blanked_but_lines_are_kept() {
        let src = "use a; // use crate::scene;\n/* use crate::x; /* nested */ still */ use b;\n";
        let out = strip_comments_and_strings(src);
        assert_eq!(out.len(), src.len());
        assert!(!out.contains("scene"));
        assert!(!out.contains("nested"));
        assert!(!out.contains("still"));
        assert!(out.contains("use a;"));
        assert!(out.contains("use b;"));
        assert_eq!(out.matches('\n').count(), 2);
    }

    #[test]
    fn doc_comments_are_blanked() {
        let out = strip_comments_and_strings("//! see crate::scene\n/// crate::logic\nfn f() {}\n");
        assert!(!out.contains("crate"));
        assert!(out.contains("fn f() {}"));
    }

    #[test]
    fn string_contents_are_blanked() {
        let src = r#"let s = "crate::scene \" quoted"; let t = 1;"#;
        let out = strip_comments_and_strings(src);
        assert!(!out.contains("scene"));
        assert!(out.contains("let t = 1;"));
        assert_eq!(out.len(), src.len());
    }

    #[test]
    fn raw_strings_are_blanked() {
        let src = "let s = r#\"use crate::scene; \"inner\" \"#; let u = br\"x::y\"; ok();";
        let out = strip_comments_and_strings(src);
        assert!(!out.contains("scene"));
        assert!(!out.contains("inner"));
        assert!(!out.contains("x::y"));
        assert!(out.contains("ok();"));
    }

    #[test]
    fn c_raw_strings_are_blanked() {
        let out = strip_comments_and_strings("let s = cr#\"crate::scene \"x\" \"#; ok();");
        assert!(!out.contains("scene"));
        assert!(out.contains("ok();"));
    }

    #[test]
    fn raw_identifiers_are_not_strings() {
        let out = strip_comments_and_strings("let r#type = 1; let x = \"a\";");
        assert!(out.contains("r#type = 1"));
    }

    #[test]
    fn char_literals_are_blanked_and_lifetimes_kept() {
        let src = "fn f<'a>(x: &'a str) -> char { if x == \"\" { '{' } else { '\\'' } }";
        let out = strip_comments_and_strings(src);
        assert!(out.contains("<'a>"));
        assert!(out.contains("&'a str"));
        // The braces inside the char literals are gone, so braces balance.
        assert_eq!(out.matches('{').count(), out.matches('}').count());
    }

    #[test]
    fn multibyte_text_keeps_offsets() {
        let src = "// héllo → world\nuse a;";
        let out = strip_comments_and_strings(src);
        assert_eq!(out.len(), src.len());
        assert_eq!(&out[src.find("use").unwrap_or(0)..], "use a;");
    }

    #[test]
    fn tokenize_splits_paths_and_punctuation() {
        let tokens = tokenize("use crate::{a::b, c};");
        let texts: Vec<&str> = tokens.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(texts, ["use", "crate", "::", "{", "a", "::", "b", ",", "c", "}", ";"]);
        assert_eq!(tokens[1].offset, 4);
    }

    #[test]
    fn tokenize_keeps_dollar_crate_as_one_ident() {
        let tokens = tokenize("$crate::utils::x");
        assert_eq!(tokens[0].text, "$crate");
        assert!(tokens[0].is_ident());
    }

    #[test]
    fn line_numbers_are_one_based() {
        let text = "a\nb\nc";
        assert_eq!(line_of(text, 0), 1);
        assert_eq!(line_of(text, 2), 2);
        assert_eq!(line_of(text, 4), 3);
    }
}
