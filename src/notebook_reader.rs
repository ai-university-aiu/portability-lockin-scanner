// Import the other readers - Purpose: Cells hold Python or SQL
use crate::{python_reader::python_reader_read, strict_json::strict_json_parse, structured_query_reader::structured_query_reader_read};
// Import the unit types - Purpose: The shape the reader produces
use crate::text_unit::{text_unit_value, TextUnit, UnitKind};
// Import the JSON value - Purpose: A notebook is a JSON document
use serde_json::Value;

// Define a function called notebook_reader_read - Purpose: Read code cells only, never outputs
pub fn notebook_reader_read(bytes: &[u8]) -> Result<Vec<TextUnit>, String> {
    // Read strict JSON - Purpose: Repeated keys and deep nesting are refused
    let document = strict_json_parse(bytes).map_err(|reason| format!("the notebook is not acceptable JSON: {reason}"))?;
    // Require the cell list - Purpose: Without it nothing can be read
    let cells = document.get("cells").and_then(Value::as_array).ok_or("the notebook has no list of cells")?;
    // Start the list - Purpose: Collect units
    let mut units = Vec::new();
    // Loop over all cells, counting from one - Purpose: The number matches what a viewer shows
    for (position, cell) in cells.iter().enumerate() {
        // Skip text cells - Purpose: Only code runs
        if cell.get("cell_type").and_then(Value::as_str) != Some("code") {
            // Next cell - Purpose: Nothing to scan
            continue;
        }
        // Read the source as one text - Purpose: It is a string or a list of lines
        let source = match cell.get("source") {
            // A single string - Purpose: Use it
            Some(Value::String(text)) => text.clone(),
            // A list of lines - Purpose: Join them
            Some(Value::Array(lines)) => lines.iter().map(|line| line.as_str().ok_or("a cell source line is not a string")).collect::<Result<String, _>>()?,
            // Anything else - Purpose: Never skip silently
            _ => return Err(format!("cell {} has no readable source", position + 1)),
        };
        // Read the cell - Purpose: Magics, SQL or Python
        let found = notebook_reader_cell(&source, true).map_err(|reason| format!("cell {}: {reason}", position + 1))?;
        // Keep the units with their cell number - Purpose: Point at the cell
        units.extend(found.into_iter().map(|unit| TextUnit { cell: Some(position + 1), ..unit }));
    }
    // Return the units - Purpose: Finished
    Ok(units)
}

// Define a function called notebook_reader_shell_words - Purpose: Find addresses in shell or other non-Python lines
fn notebook_reader_shell_words(text: &str, line: usize, units: &mut Vec<TextUnit>) {
    // Loop over the words - Purpose: Each word is checked as a string
    for word in text.split_whitespace() {
        // Add the unit - Purpose: Address rules apply
        units.push(text_unit_value(UnitKind::Text, word.trim_matches(['"', '\'']).to_string(), line, 1));
    }
}

// Define a function called notebook_reader_shift - Purpose: Move units down by the lines that came before them
fn notebook_reader_shift(units: Vec<TextUnit>, lines: usize) -> impl Iterator<Item = TextUnit> {
    // Shift every unit and word - Purpose: Lines count from the top of the cell
    units.into_iter().map(move |mut unit| {
        // Shift the unit - Purpose: Correct its line
        unit.line += lines;
        // Shift its words - Purpose: Correct their lines
        unit.words.iter_mut().for_each(|word| word.line += lines);
        // Return the unit - Purpose: Corrected
        unit
    })
}

// Define a function called notebook_reader_cell - Purpose: Read one code cell, allowing one wrapping magic
fn notebook_reader_cell(source: &str, cell_magic_allowed: bool) -> Result<Vec<TextUnit>, String> {
    // Start the units and the Python text - Purpose: Non-Python lines are replaced to keep line numbers
    let (mut units, mut python) = (Vec::new(), String::new());
    // Find the first line that has content - Purpose: A cell magic must come first
    let first = source.lines().position(|line| !line.trim().is_empty()).unwrap_or(0);
    // Read that line - Purpose: Test for a cell magic
    let opening = source.lines().nth(first).unwrap_or("").trim();
    // Handle a cell magic - Purpose: It decides the language of the whole cell
    if cell_magic_allowed && opening.starts_with("%%") {
        // Take the magic name - Purpose: Magic rules apply
        let magic = opening.split_whitespace().next().unwrap_or("");
        // Add the unit - Purpose: One per magic
        units.push(text_unit_value(UnitKind::Magic, magic.to_string(), first + 1, 1));
        // Take the body - Purpose: Everything after the magic line
        let body: String = source.split_inclusive('\n').skip(first + 1).collect();
        // Choose by magic - Purpose: SQL, Python or something else
        match magic {
            // SQL magics - Purpose: Read the body as SQL
            "%%sql" | "%%bigquery" | "%%bq" => units.extend(notebook_reader_shift(structured_query_reader_read(&body)?, first + 1)),
            // Magics that wrap Python - Purpose: Read the body as Python, once, so nesting cannot recurse
            "%%time" | "%%timeit" | "%%capture" | "%%prun" => units.extend(notebook_reader_shift(notebook_reader_cell(&body, false)?, first + 1)),
            // Shell, files and markup - Purpose: Still find addresses
            _ => body.lines().enumerate().for_each(|(offset, line)| notebook_reader_shell_words(line, first + 2 + offset, &mut units)),
        }
        // Return the units - Purpose: The cell is done
        return Ok(units);
    }
    // Loop over the lines - Purpose: Separate line magics and shell commands
    for (offset, line) in source.lines().enumerate() {
        // Trim the start - Purpose: Find the mark
        let trimmed = line.trim_start();
        // Test for a magic or shell line - Purpose: Neither is Python
        if trimmed.starts_with('%') || trimmed.starts_with('!') {
            // Split the first word - Purpose: The magic name
            let (magic, rest) = trimmed.split_once(char::is_whitespace).unwrap_or((trimmed, ""));
            // Record a magic - Purpose: Magic rules apply
            if magic.starts_with('%') {
                // Add the unit - Purpose: One per magic
                units.push(text_unit_value(UnitKind::Magic, magic.to_string(), offset + 1, 1));
            }
            // Read a SQL line magic as SQL when it parses - Purpose: Statement rules apply
            match if matches!(magic, "%sql" | "%bigquery" | "%bq") { structured_query_reader_read(rest).ok() } else { None } {
                // Good SQL - Purpose: Keep the units
                Some(found) => units.extend(notebook_reader_shift(found, offset)),
                // Anything else - Purpose: Shell commands often name storage
                None => notebook_reader_shell_words(trimmed, offset + 1, &mut units),
            }
            // Keep the indentation and a harmless statement - Purpose: Blocks stay valid and line numbers hold
            python.push_str(&" ".repeat(line.len() - trimmed.len()));
            // Add the statement - Purpose: A magic may be the only line of a block
            python.push_str("pass");
        } else {
            // Keep the Python line - Purpose: Read it below
            python.push_str(line);
        }
        // End the line - Purpose: Keep line numbers
        python.push('\n');
    }
    // Read the Python - Purpose: Imports, calls, strings and comments
    units.extend(python_reader_read(&python)?);
    // Return the units - Purpose: Finished
    Ok(units)
}
