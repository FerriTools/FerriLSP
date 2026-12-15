//! Incremental document store with UTF-16 <-> byte offset conversion for LSP compliance.

use std::collections::HashMap;

use crate::analyzer::parser::{analyze, AnalysisResult};
use crate::lsp::protocol::{Position, Range};

#[derive(Debug, Clone)]
pub struct TextDocument {
    pub uri: String,
    pub language_id: String,
    pub version: i32,
    pub text: String,
    pub analysis: AnalysisResult,
}

impl TextDocument {
    pub fn new(uri: String, language_id: String, version: i32, text: String) -> Self {
        let analysis = analyze(&text);
        Self {
            uri,
            language_id,
            version,
            text,
            analysis,
        }
    }

    pub fn update_full(&mut self, version: i32, new_text: String) {
        self.version = version;
        self.text = new_text;
        self.analysis = analyze(&self.text);
    }

    pub fn apply_incremental_change(&mut self, range: Range, new_text: &str) {
        let start = position_to_byte_offset(&self.text, range.start);
        let end = position_to_byte_offset(&self.text, range.end);
        if start <= end && end <= self.text.len() {
            self.text.replace_range(start..end, new_text);
        }
    }

    pub fn reanalyze(&mut self) {
        self.analysis = analyze(&self.text);
    }

    pub fn line_count(&self) -> u32 {
        self.text.lines().count().max(1) as u32
    }

    pub fn full_range(&self) -> Range {
        let lines: Vec<&str> = self.text.split('\n').collect();
        let last_line = lines.len().saturating_sub(1) as u32;
        let last_col = lines
            .last()
            .map(|l| l.encode_utf16().count() as u32)
            .unwrap_or(0);
        Range {
            start: Position {
                line: 0,
                character: 0,
            },
            end: Position {
                line: last_line,
                character: last_col,
            },
        }
    }

    pub fn word_prefix_at(&self, pos: Position) -> String {
        let offset = position_to_byte_offset(&self.text, pos);
        let prefix_slice = &self.text[..offset];
        let start = prefix_slice
            .rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
            .map(|idx| idx + 1)
            .unwrap_or(0);
        prefix_slice[start..].to_string()
    }
}

#[derive(Debug, Default)]
pub struct DocumentStore {
    docs: HashMap<String, TextDocument>,
}

impl DocumentStore {
    pub fn open(&mut self, uri: String, language_id: String, version: i32, text: String) -> &TextDocument {
        let doc = TextDocument::new(uri.clone(), language_id, version, text);
        self.docs.insert(uri.clone(), doc);
        &self.docs[&uri]
    }

    pub fn get(&self, uri: &str) -> Option<&TextDocument> {
        self.docs.get(uri)
    }

    pub fn get_mut(&mut self, uri: &str) -> Option<&mut TextDocument> {
        self.docs.get_mut(uri)
    }

    pub fn close(&mut self, uri: &str) {
        self.docs.remove(uri);
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &TextDocument)> {
        self.docs.iter()
    }

    pub fn len(&self) -> usize {
        self.docs.len()
    }
}

pub fn position_to_byte_offset(text: &str, pos: Position) -> usize {
    let mut cur_line: u32 = 0;
    let mut cur_utf16: u32 = 0;
    for (byte_idx, ch) in text.char_indices() {
        if cur_line == pos.line && cur_utf16 >= pos.character {
            return byte_idx;
        }
        if ch == '\n' {
            if cur_line == pos.line {
                return byte_idx;
            }
            cur_line += 1;
            cur_utf16 = 0;
        } else {
            cur_utf16 += ch.len_utf16() as u32;
        }
    }
    text.len()
}
