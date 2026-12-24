// Import the unit types - Purpose: The shape the reader produces
use crate::text_unit::{text_unit_comment_words, text_unit_value, TextUnit, UnitKind};
// Import the YAML event parser - Purpose: It reports positions and never expands aliases by itself
use saphyr_parser::{Event, Parser, ScalarStyle};
// Import the ordered set - Purpose: Find repeated keys
use std::collections::BTreeSet;

// Set the deepest allowed nesting - Purpose: Refuse structures built to exhaust memory
const PIPELINE_READER_DEPTH_LIMIT: usize = 64;

// Define one open collection - Purpose: Know the keys on the way down
struct Frame {
    // The keys seen in a mapping - Purpose: Refuse repeats
    seen: Option<BTreeSet<String>>,
    // The key now waiting for its value - Purpose: Build paths
    key: Option<String>,
}

// Define a function called pipeline_reader_read - Purpose: Turn YAML text into key path, value and comment units
pub fn pipeline_reader_read(text: &str) -> Result<Vec<TextUnit>, String> {
    // Start the lists - Purpose: Units, open collections and scalar spans
    let (mut units, mut frames, mut spans) = (Vec::new(), Vec::<Frame>::new(), Vec::new());
    // Loop over the parser events - Purpose: No tree is built, so aliases cost nothing
    for step in Parser::new_from_str(text) {
        // Take the event or fail - Purpose: Never skip silently
        let (event, span) = step.map_err(|error| format!("the YAML cannot be parsed at line {}", error.marker().line()))?;
        // Take the place - Purpose: Lines from one, columns from one
        let (line, column) = (span.start.line(), span.start.col() + 1);
        // Test whether a mapping waits for a key - Purpose: The next node is then a key
        let expects_key = frames.last().is_some_and(|frame| frame.seen.is_some() && frame.key.is_none());
        // Choose by event - Purpose: Scalars, collections and aliases
        match event {
            // A scalar - Purpose: A key or a value
            Event::Scalar(value, style, _, _) => {
                // Remember its span - Purpose: A hash inside it is not a comment
                spans.push((span.start.index(), span.end.index(), matches!(style, ScalarStyle::Literal | ScalarStyle::Folded)));
                // Handle a key - Purpose: Paths are made of keys
                if expects_key {
                    // Record the key - Purpose: Refuse a repeat
                    pipeline_reader_key(&mut frames, &value, line)?;
                    // Build the path - Purpose: Path rules apply
                    let path: Vec<String> = frames.iter().filter_map(|frame| frame.key.clone()).collect();
                    // Add the unit - Purpose: One per key
                    units.push(TextUnit { key_path: path, ..text_unit_value(UnitKind::KeyPath, String::new(), line, column) });
                } else {
                    // Handle a literal block line by line - Purpose: Report the true line
                    if style == ScalarStyle::Literal {
                        // Loop over the block lines - Purpose: The body starts on the line after its mark
                        for (offset, part) in value.lines().enumerate() {
                            // Add the unit - Purpose: Address rules apply
                            units.push(text_unit_value(UnitKind::Text, part.to_string(), line + 1 + offset, 1));
                        }
                    } else {
                        // Add the unit - Purpose: Address rules apply
                        units.push(text_unit_value(UnitKind::Text, value.to_string(), line, column));
                    }
                    // The value is done - Purpose: The mapping waits for its next key
                    pipeline_reader_value_done(&mut frames);
                }
            }
            // An alias - Purpose: Its target was already scanned where it was written
            Event::Alias(_) => {
                // An alias used as a key - Purpose: Give it a stand-in name
                if expects_key {
                    // Record a stand-in - Purpose: Keep keys and values paired
                    pipeline_reader_key(&mut frames, &format!("alias_at_{}", span.start.index()), line)?;
                } else {
                    // The value is done - Purpose: The mapping waits for its next key
                    pipeline_reader_value_done(&mut frames);
                }
            }
            // A mapping or list opens - Purpose: Go one level deeper
            Event::MappingStart(..) | Event::SequenceStart(..) => {
                // Refuse a collection used as a key - Purpose: Paths need plain keys
                if expects_key {
                    // Return the refusal - Purpose: Never skip silently
                    return Err(format!("a key on line {line} is not a plain value"));
                }
                // Refuse deep nesting - Purpose: Guard memory
                if frames.len() >= PIPELINE_READER_DEPTH_LIMIT {
                    // Return the refusal - Purpose: Name the limit
                    return Err("nesting is deeper than 64 levels".to_string());
                }
                // Open the frame - Purpose: Mappings track keys
                frames.push(Frame { seen: matches!(event, Event::MappingStart(..)).then(BTreeSet::new), key: None });
            }
            // A collection closes - Purpose: Go back up
            Event::MappingEnd | Event::SequenceEnd => {
                // Drop the frame - Purpose: Leave the collection
                frames.pop();
                // The parent value is done - Purpose: It waits for its next key
                pipeline_reader_value_done(&mut frames);
            }
            // Stream and document marks - Purpose: Nothing to scan
            _ => {}
        }
    }
    // Add the comment units - Purpose: The parser does not report comments
    pipeline_reader_comments(text, &spans, &mut units);
    // Return the units - Purpose: Finished
    Ok(units)
}

// Define a function called pipeline_reader_key - Purpose: Record a mapping key and refuse repeats
fn pipeline_reader_key(frames: &mut [Frame], key: &str, line: usize) -> Result<(), String> {
    // Take the open mapping - Purpose: The key belongs to it
    if let Some(frame) = frames.last_mut() {
        // Refuse a repeat - Purpose: A repeated key hides one of two meanings
        if frame.seen.as_mut().is_some_and(|seen| !seen.insert(key.to_string())) {
            // Return the refusal - Purpose: Name the line
            return Err(format!("a key is repeated on line {line}"));
        }
        // Keep the key - Purpose: It names the coming value
        frame.key = Some(key.to_string());
    }
    // Report success - Purpose: Continue
    Ok(())
}

// Define a function called pipeline_reader_value_done - Purpose: Forget the key once its value has been read
fn pipeline_reader_value_done(frames: &mut [Frame]) {
    // Clear the waiting key - Purpose: The next scalar in a mapping is a key
    if let Some(frame) = frames.last_mut() {
        // Clear it - Purpose: Done
        frame.key = None;
    }
}

// Define a function called pipeline_reader_comments - Purpose: Find comments outside every scalar
fn pipeline_reader_comments(text: &str, spans: &[(usize, usize, bool)], units: &mut Vec<TextUnit>) {
    // Collect the characters - Purpose: Spans count characters
    let characters: Vec<char> = text.chars().collect();
    // Mark positions inside scalars - Purpose: A hash there is data
    let mut inside = vec![false; characters.len()];
    // Loop over the spans - Purpose: Mark each one
    for &(start, end, block) in spans {
        // Skip the header line of a block scalar - Purpose: A comment may follow its mark
        let from = if block { (start..end.min(characters.len())).find(|&index| characters[index] == '\n').unwrap_or(start) } else { start };
        // Mark the range - Purpose: Protect the data
        inside.iter_mut().take(end).skip(from).for_each(|flag| *flag = true);
    }
    // Start the place - Purpose: Walk the text once
    let (mut line, mut column, mut index) = (1, 1, 0);
    // Loop over the characters - Purpose: Find comment marks
    while index < characters.len() {
        // A comment starts at a hash after a space or at a line start - Purpose: The YAML rule
        if characters[index] == '#' && !inside[index] && (index == 0 || characters[index - 1].is_whitespace()) {
            // Read to the line end - Purpose: The comment text
            let body: String = characters[index + 1..].iter().take_while(|&&letter| letter != '\n').collect();
            // Jump to the line end - Purpose: Do not rescan the comment
            index += 1 + body.chars().count();
            // Add the unit - Purpose: Matched only on request
            units.push(TextUnit { words: text_unit_comment_words(&body, line, column + 1), ..text_unit_value(UnitKind::PipelineComment, body, line, column) });
            // Next character - Purpose: The line break is handled below
            continue;
        }
        // Advance the place - Purpose: Count lines and columns
        if characters[index] == '\n' {
            // New line - Purpose: Restart the column
            (line, column) = (line + 1, 1);
        } else {
            // Same line - Purpose: Advance
            column += 1;
        }
        // Advance the index - Purpose: Next character
        index += 1;
    }
}
