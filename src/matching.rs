// Import the rule types - Purpose: What to look for
use crate::rule_table::{PatternKind, Platform, Rule, RuleTable, Severity};
// Import the unit types - Purpose: What to look in
use crate::text_unit::{TextUnit, UnitKind, Word};
// Import the serializer - Purpose: Findings are written into reports
use serde::Serialize;

// Set the longest matched text - Purpose: A file cannot flood the terminal
const MATCHING_TEXT_LIMIT: usize = 120;

// Derive common behaviors - Purpose: Findings are copied and compared
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
// Define one finding - Purpose: One construct at one place
pub struct Finding {
    // The rule - Purpose: Explain the verdict
    pub rule_identifier: String,
    // The owning vendor - Purpose: Group
    pub platform: Platform,
    // The weight - Purpose: Gate
    pub severity: Severity,
    // The file relative to the root - Purpose: Point at it
    pub file: String,
    // The notebook cell, or null - Purpose: Point at it
    pub cell: Option<usize>,
    // The line - Purpose: Point at it
    pub line: usize,
    // The column - Purpose: Point at it
    pub column: usize,
    // The text found - Purpose: Show it
    pub matched_text: String,
    // The cost sentence - Purpose: Say what leaving requires
    pub exit_cost_note: String,
    // Whether the rule has evidence - Purpose: Unverified rules are marked
    pub verified: bool,
    // Whether it works on the move target - Purpose: Such hits do not count
    pub works_on_target: bool,
    // Leave the next member out of the report - Purpose: It is only used to apply the target
    #[serde(skip)]
    // Other platforms where it works - Purpose: Apply the target
    pub also_supported_on: Vec<Platform>,
}

// Define a function called matching_printable - Purpose: Replace characters that could disturb a terminal
pub fn matching_printable(text: &str) -> String {
    // Replace controls and direction marks - Purpose: Text from files and names is untrusted
    text.chars().map(|letter| if letter.is_control() || matches!(letter, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') { ' ' } else { letter }).collect()
}

// Define a function called matching_clean_text - Purpose: Remove control characters and cut long text
pub fn matching_clean_text(text: &str) -> String {
    // Replace, then cut - Purpose: A file cannot flood or disturb the terminal
    matching_printable(text).chars().take(MATCHING_TEXT_LIMIT).collect()
}

// Define a function called matching_word_equals - Purpose: Compare a word with a pattern item
fn matching_word_equals(word: &Word, item: &str) -> bool {
    // A quoted name is never a keyword; case is ignored - Purpose: SQL ignores letter case
    !word.quoted && word.text.eq_ignore_ascii_case(item)
}

// Define a function called matching_without_filler - Purpose: Drop the optional words that may sit inside a statement opening
fn matching_without_filler(words: &[Word]) -> Vec<&Word> {
    // Start the list and the place - Purpose: One pass
    let (mut kept, mut position) = (Vec::new(), 0);
    // Loop over the words - Purpose: Skip whole filler phrases only
    while position < words.len() {
        // Look for a filler phrase here - Purpose: Both are optional in SQL
        let filler = [&["or", "replace"][..], &["if", "not", "exists"][..]].into_iter().find(|phrase| matching_phrase_at(&words[position..], phrase));
        // Skip it or keep the word - Purpose: Always make progress
        match filler {
            // Skip the phrase - Purpose: It carries no meaning for matching
            Some(phrase) => position += phrase.len(),
            // Keep the word - Purpose: Ordinary word
            None => {
                // Add it - Purpose: In order
                kept.push(&words[position]);
                // Advance - Purpose: Next word
                position += 1;
            }
        }
    }
    // Return the words - Purpose: Ready to match
    kept
}

// Define a function called matching_phrase_at - Purpose: Test that the words here are exactly the phrase
fn matching_phrase_at<W: std::borrow::Borrow<Word>>(words: &[W], phrase: &[&str]) -> bool {
    // Enough words and each equal - Purpose: Side by side
    words.len() >= phrase.len() && words.iter().zip(phrase).all(|(word, item)| matching_word_equals(word.borrow(), item))
}

// Define a function called matching_sequences - Purpose: Find the pattern items in order; words inside one item sit side by side, other words may sit between items
fn matching_sequences(words: &[Word], pattern: &[&str]) -> Vec<(usize, usize, String)> {
    // Drop the optional words - Purpose: CREATE OR REPLACE MODEL counts as CREATE MODEL
    let words = matching_without_filler(words);
    // Split each item into its words - Purpose: An item may be a phrase
    let phrases: Vec<Vec<&str>> = pattern.iter().map(|item| item.split_whitespace().collect()).collect();
    // Start the hits, the progress and the place - Purpose: One pass, never restarting
    let (mut hits, mut wanted, mut first, mut position) = (Vec::new(), 0, (0, 0), 0);
    // Loop over the words - Purpose: Advance through the pattern
    while position < words.len() {
        // Take the wanted phrase - Purpose: None for an empty pattern
        let Some(phrase) = phrases.get(wanted).filter(|phrase| !phrase.is_empty()) else { break };
        // Move on when it does not start here - Purpose: Try the next word
        if !matching_phrase_at(&words[position..], phrase) {
            // Advance - Purpose: Gap between items
            position += 1;
            // Next word - Purpose: Continue
            continue;
        }
        // Remember where the match began - Purpose: Report the first word
        if wanted == 0 {
            // Keep the place - Purpose: Line and column
            first = (words[position].line, words[position].column);
        }
        // Advance past the phrase - Purpose: Look for the next item
        (position, wanted) = (position + phrase.len(), wanted + 1);
        // Record a full match and start over - Purpose: Find later matches too
        if wanted == phrases.len() {
            // Keep it - Purpose: One hit
            hits.push((first.0, first.1, pattern.join(" ")));
            // Start over - Purpose: Matches do not overlap
            wanted = 0;
        }
    }
    // Return the hits - Purpose: Possibly none
    hits
}

// Define a function called matching_segments - Purpose: Compare names part by part
fn matching_segments(found: &[&str], pattern: &[String]) -> bool {
    // Same length and every part equal or wild - Purpose: any_segment matches one name
    found.len() == pattern.len() && found.iter().zip(pattern).all(|(part, item)| item == "any_segment" || part.eq_ignore_ascii_case(item))
}

// Define a function called matching_functions - Purpose: Find called SQL functions by name
fn matching_functions(words: &[Word], pattern: &[String]) -> Vec<(usize, usize, String)> {
    // Start the hits - Purpose: Collect
    let mut hits = Vec::new();
    // Loop over opening brackets - Purpose: A function name comes before one
    for (position, _) in words.iter().enumerate().filter(|(_, word)| word.text == "(") {
        // Need enough words for the dotted name - Purpose: Names and dots alternate
        let Some(start) = position.checked_sub(pattern.len() * 2 - 1) else { continue };
        // Take the slice - Purpose: The possible name
        let slice = &words[start..position];
        // Require dots between parts - Purpose: Shape of a dotted name
        if slice.iter().skip(1).step_by(2).any(|word| word.text != ".") {
            // Next bracket - Purpose: Not this shape
            continue;
        }
        // Take the name parts - Purpose: Compare them
        let parts: Vec<&str> = slice.iter().step_by(2).map(|word| word.text.as_str()).collect();
        // Compare and require that no longer dotted name precedes - Purpose: Match the whole name
        if matching_segments(&parts, pattern) && (start == 0 || words[start - 1].text != ".") {
            // Keep the hit - Purpose: At the first part
            hits.push((slice[0].line, slice[0].column, parts.join(".")));
        }
    }
    // Return the hits - Purpose: Possibly none
    hits
}

// Define a function called matching_address - Purpose: Find the word in a value that starts with the prefix
fn matching_address(value: &str, prefix: &str) -> Option<String> {
    // Lower the prefix once - Purpose: Address schemes ignore letter case
    let wanted = prefix.to_ascii_lowercase();
    // Split at spaces and marks that precede values - Purpose: Command lines embed addresses
    value.split(|letter: char| letter.is_whitespace() || "\"'=,(".contains(letter)).find(|word| word.to_ascii_lowercase().starts_with(&wanted)).map(str::to_string)
}

// Define a function called matching_contains - Purpose: Containment without letter case
fn matching_contains(value: &str, needle: &str) -> bool {
    // Compare lowered copies - Purpose: Names vary in case
    value.to_ascii_lowercase().contains(&needle.to_ascii_lowercase())
}

// Define a function called matching_comment - Purpose: Find a rule's pattern text inside a comment
fn matching_comment(unit: &TextUnit, rule: &Rule) -> Vec<(usize, usize, String)> {
    // Take the real words of the pattern - Purpose: Comments have no punctuation or wildcards
    let words: Vec<&str> = rule.pattern.iter().flat_map(|item| item.split_whitespace()).filter(|item| *item != "any_segment" && item.chars().all(|letter| letter.is_alphanumeric() || letter == '_')).collect();
    // Report containment at the comment's place - Purpose: Shared by the text kinds
    let text = |needle: String| matching_contains(&unit.value, &needle).then(|| (unit.line, unit.column, needle.clone())).into_iter().collect::<Vec<_>>();
    // Choose by rule kind, limited to the comment's language - Purpose: A SQL rule does not read Python comments
    match rule.pattern_kind {
        // SQL rules - Purpose: Same ordered match on comment words
        PatternKind::SqlTokenSequence | PatternKind::SqlFunctionName if unit.kind == UnitKind::StructuredQueryComment => matching_sequences(&unit.words, &words),
        // Addresses and images in any comment - Purpose: Text containment
        PatternKind::StringPrefix | PatternKind::StringContains => text(rule.pattern.concat()),
        // Python names in Python comments - Purpose: Text containment
        PatternKind::PythonImport | PatternKind::PythonCallName if unit.kind == UnitKind::PythonComment => text(rule.pattern.join(".")),
        // Everything else - Purpose: Key paths and magics have no comment form
        _ => Vec::new(),
    }
}

// Define a function called matching_rule_hits - Purpose: Apply one rule to one unit
fn matching_rule_hits(unit: &TextUnit, rule: &Rule) -> Vec<(usize, usize, String)> {
    // Make a single hit at the unit's place - Purpose: Shared by name comparisons
    let here = |found: bool, text: &str| found.then(|| (unit.line, unit.column, text.to_string())).into_iter().collect::<Vec<_>>();
    // Choose by unit and rule kind - Purpose: A rule applies only where it makes sense
    match (unit.kind, rule.pattern_kind) {
        // Sequences in statements - Purpose: SQL clauses
        (UnitKind::Statement, PatternKind::SqlTokenSequence) => matching_sequences(&unit.words, &rule.pattern.iter().map(String::as_str).collect::<Vec<_>>()),
        // Functions in statements - Purpose: SQL functions
        (UnitKind::Statement, PatternKind::SqlFunctionName) => matching_functions(&unit.words, &rule.pattern),
        // Prefix in strings - Purpose: Addresses
        (UnitKind::Text, PatternKind::StringPrefix) => matching_address(&unit.value, &rule.pattern.concat()).map(|word| (unit.line, unit.column, word)).into_iter().collect(),
        // Containment in strings - Purpose: Images
        (UnitKind::Text, PatternKind::StringContains) => here(matching_contains(&unit.value, &rule.pattern.concat()), &unit.value),
        // The end of a key path - Purpose: Settings
        (UnitKind::KeyPath, PatternKind::YamlKeyPath) => {
            // Take the last keys - Purpose: As many as the pattern has
            let tail: Vec<&str> = unit.key_path.iter().skip(unit.key_path.len().saturating_sub(rule.pattern.len())).map(String::as_str).collect();
            // Compare them - Purpose: Report the whole path
            here(matching_segments(&tail, &rule.pattern), &unit.key_path.join("."))
        }
        // Imports - Purpose: The library or anything inside it
        (UnitKind::Import, PatternKind::PythonImport) => here(unit.value == rule.pattern.join(".") || unit.value.starts_with(&format!("{}.", rule.pattern.join("."))), &unit.value),
        // Calls - Purpose: The name alone or after a dot
        (UnitKind::Call, PatternKind::PythonCallName) => here(unit.value == rule.pattern.join(".") || unit.value.ends_with(&format!(".{}", rule.pattern.join("."))), &unit.value),
        // Magics - Purpose: The exact magic
        (UnitKind::Magic, PatternKind::NotebookMagic) => here(unit.value == rule.pattern.concat(), &unit.value),
        // Comments of every language - Purpose: Only reached on request
        (UnitKind::StructuredQueryComment | UnitKind::PipelineComment | UnitKind::PythonComment, _) => matching_comment(unit, rule),
        // Everything else - Purpose: The rule does not apply
        _ => Vec::new(),
    }
}

// Define a function called matching_match_unit - Purpose: Apply every rule to one unit
pub fn matching_match_unit(unit: &TextUnit, table: &RuleTable, file: &str, include_comments: bool, findings: &mut Vec<Finding>) {
    // Skip comments unless asked - Purpose: A mention is not a use
    if !include_comments && matches!(unit.kind, UnitKind::StructuredQueryComment | UnitKind::PipelineComment | UnitKind::PythonComment) {
        // Leave - Purpose: Nothing to add
        return;
    }
    // Loop over the rules - Purpose: Each may hit
    for rule in &table.rules {
        // Add each hit - Purpose: With its explanation
        findings.extend(matching_rule_hits(unit, rule).into_iter().map(|(line, column, text)| Finding { rule_identifier: rule.rule_identifier.clone(), platform: rule.platform, severity: rule.severity, file: file.to_string(), cell: unit.cell, line, column, matched_text: matching_clean_text(&text), exit_cost_note: rule.exit_cost_note.clone(), verified: rule.evidence_address.is_some(), works_on_target: false, also_supported_on: rule.also_supported_on.clone() }));
    }
}

// Define a function called matching_apply_target - Purpose: Mark hits that keep working after the move
pub fn matching_apply_target(findings: &mut [Finding], target: Option<Platform>) {
    // Loop over the findings - Purpose: Judge each one
    for finding in findings {
        // Mark those owned by or supported on the target - Purpose: They are not exit costs
        finding.works_on_target = target.is_some_and(|wanted| finding.platform == wanted || finding.also_supported_on.contains(&wanted));
    }
}
