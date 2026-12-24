// Import the shared cursor - Purpose: The same character walking as SQL
use crate::structured_query_reader::Cursor;
// Import the unit types - Purpose: The shape the reader produces
use crate::text_unit::{text_unit_comment_words, text_unit_value, TextUnit, UnitKind};

// Define one Python token - Purpose: Enough to find imports and calls
struct Token {
    // The text of a name or mark - Purpose: What is compared
    text: String,
    // The line - Purpose: Report places
    line: usize,
    // The column - Purpose: Report places
    column: usize,
}

// Define a function called python_reader_read - Purpose: Turn Python text into import, call, string and comment units without running it
pub fn python_reader_read(text: &str) -> Result<Vec<TextUnit>, String> {
    // Start the cursor and lists - Purpose: One pass over the text
    let (mut cursor, mut units, mut tokens) = (Cursor::new(text), Vec::new(), Vec::<Token>::new());
    // Start the bracket depth - Purpose: Line breaks inside brackets do not end a statement
    let mut depth = 0usize;
    // Loop over the text - Purpose: One token per turn
    while let Some(letter) = cursor.peek(0) {
        // Remember the place - Purpose: Tokens report where they start
        let (line, column) = (cursor.line, cursor.column);
        // Choose by the first character - Purpose: Comments, strings, names, marks
        if letter == '#' {
            // Read the comment - Purpose: Keep it apart from code
            let body = cursor.rest_of_line();
            // Add the unit - Purpose: Matched only on request
            units.push(TextUnit { words: text_unit_comment_words(&body, line, column), ..text_unit_value(UnitKind::PythonComment, body, line, column) });
        // Otherwise test for a quote - Purpose: Strings are data
        } else if letter == '\'' || letter == '"' {
            // Test for a triple quote - Purpose: Long strings
            let triple = cursor.peek(1) == Some(letter) && cursor.peek(2) == Some(letter);
            // Consume the opening marks - Purpose: They are not part of the value
            for _ in 0..if triple { 3 } else { 1 } {
                // Consume one - Purpose: Advance
                cursor.step();
            }
            // Read the body - Purpose: The string value
            let body = cursor.quoted_body(letter, triple, true)?;
            // Add the unit - Purpose: Address rules apply to it
            units.push(text_unit_value(UnitKind::Text, body, line, column));
            // Leave a placeholder token - Purpose: A string separates names
            tokens.push(Token { text: "\"".to_string(), line, column });
        // Otherwise test for a name - Purpose: Imports and calls are names
        } else if letter.is_alphanumeric() || letter == '_' {
            // Start the name - Purpose: Collect
            let mut name = String::new();
            // Loop over name characters - Purpose: Keep the word whole
            while cursor.peek(0).is_some_and(|next| next.is_alphanumeric() || next == '_') {
                // Collect - Purpose: Grow the word
                name.extend(cursor.step());
            }
            // Drop a string prefix such as f or rb - Purpose: It is part of the string that follows
            if !(name.len() <= 2 && name.chars().all(|mark| "rbufRBUF".contains(mark)) && cursor.peek(0).is_some_and(|next| next == '"' || next == '\'')) {
                // Keep the name - Purpose: Imports and calls use it
                tokens.push(Token { text: name, line, column });
            }
        } else {
            // Consume the mark - Purpose: Spaces, brackets and operators
            cursor.step();
            // Track the bracket depth - Purpose: Find where statements end
            match letter {
                // Opening bracket - Purpose: Deeper
                '(' | '[' | '{' => depth += 1,
                // Closing bracket - Purpose: Shallower
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                // Other marks - Purpose: No change
                _ => {}
            }
            // Join a continued line - Purpose: A backslash keeps the statement open
            if letter == '\\' && cursor.peek(0) == Some('\n') {
                // Consume the line break - Purpose: The statement goes on
                cursor.step();
            // Otherwise test for a statement end - Purpose: Imports stop there
            } else if (letter == '\n' && depth == 0) || letter == ';' {
                // Mark the statement end - Purpose: Imports stop here
                tokens.push(Token { text: "\n".to_string(), line, column });
            // Otherwise keep any visible mark - Purpose: Spaces carry nothing
            } else if !letter.is_whitespace() {
                // Keep the mark - Purpose: Dots and brackets shape names
                tokens.push(Token { text: letter.to_string(), line, column });
            }
        }
    }
    // Add the import units - Purpose: Vendor libraries
    python_reader_imports(&tokens, &mut units);
    // Add the call units - Purpose: Vendor functions
    python_reader_calls(&tokens, &mut units);
    // Return the units - Purpose: Finished
    Ok(units)
}

// Define a function called python_reader_is_name - Purpose: Tell names from marks
fn python_reader_is_name(token: &Token) -> bool {
    // A name starts with a letter or underscore - Purpose: Numbers are not names
    token.text.starts_with(|letter: char| letter.is_alphabetic() || letter == '_')
}

// Define a function called python_reader_dotted - Purpose: Read a name joined by dots
fn python_reader_dotted(tokens: &[Token], position: &mut usize) -> String {
    // Start the name - Purpose: Collect the parts
    let mut name = String::new();
    // Loop over name and dot pairs - Purpose: Stop at anything else
    while let Some(token) = tokens.get(*position).filter(|token| python_reader_is_name(token)) {
        // Add the part - Purpose: Grow the name
        name.push_str(&token.text);
        // Move past it - Purpose: Advance
        *position += 1;
        // Stop unless a dot follows - Purpose: The name has ended
        if tokens.get(*position).is_none_or(|next| next.text != ".") {
            // Leave the loop - Purpose: Finished
            break;
        }
        // Keep the dot - Purpose: Part of the name
        name.push('.');
        // Move past the dot - Purpose: Advance
        *position += 1;
    }
    // Return the name - Purpose: Possibly empty
    name
}

// Define a function called python_reader_imports - Purpose: Find import statements
fn python_reader_imports(tokens: &[Token], units: &mut Vec<TextUnit>) {
    // Loop over statements - Purpose: An import begins a statement
    for statement in tokens.split(|token| token.text == "\n") {
        // Find the import or from word that opens the statement or follows a block colon - Purpose: Forms such as try: import x count
        let Some(start) = (0..statement.len()).find(|&index| (statement[index].text == "import" || statement[index].text == "from") && (index == 0 || statement[index - 1].text == ":")) else { continue };
        // Start after the keyword - Purpose: A name follows
        let mut position = start + 1;
        // Read the module of a from form - Purpose: Imported names are inside it
        let module = if statement[start].text == "from" { python_reader_dotted(statement, &mut position) } else { String::new() };
        // Skip relative imports and broken forms - Purpose: They name local files
        if statement[start].text == "from" && (module.is_empty() || statement.get(position).is_none_or(|token| token.text != "import")) {
            // Next statement - Purpose: Nothing to record
            continue;
        }
        // Skip the import word of a from form - Purpose: Names follow
        if !module.is_empty() {
            // Advance - Purpose: Past the word
            position += 1;
        }
        // Loop over the listed names - Purpose: One unit each
        while position < statement.len() {
            // Remember the start - Purpose: Detect that nothing was consumed
            let before = position;
            // Read a dotted name - Purpose: The imported thing
            let name = python_reader_dotted(statement, &mut position);
            // Move past a mark - Purpose: Always make progress
            if position == before {
                // Advance - Purpose: Brackets and commas
                position += 1;
                // Next token - Purpose: Continue
                continue;
            }
            // Skip an alias - Purpose: The local nickname is not a library
            if name == "as" {
                // Skip the nickname - Purpose: One token
                position += 1;
                // Next token - Purpose: Continue
                continue;
            }
            // Join with the module - Purpose: Give the full name
            let full = if module.is_empty() { name } else { format!("{module}.{name}") };
            // Add the unit - Purpose: Import rules apply
            units.push(text_unit_value(UnitKind::Import, full, statement[start].line, statement[start].column));
        }
    }
}

// Define a function called python_reader_calls - Purpose: Find called names
fn python_reader_calls(tokens: &[Token], units: &mut Vec<TextUnit>) {
    // Start at the first token - Purpose: One pass
    let mut position = 0;
    // Loop over tokens - Purpose: Find names followed by a bracket
    while position < tokens.len() {
        // Remember the start - Purpose: Report the place and check the word before
        let start = position;
        // Read a dotted name - Purpose: The possible callee
        let name = python_reader_dotted(tokens, &mut position);
        // Move past a mark - Purpose: Always make progress
        if name.is_empty() {
            // Advance - Purpose: Not a name
            position += 1;
            // Next token - Purpose: Continue
            continue;
        }
        // Test whether this defines rather than calls - Purpose: A definition is not a use
        let defines = start > 0 && (tokens[start - 1].text == "def" || tokens[start - 1].text == "class");
        // Record a call - Purpose: A bracket follows the name
        if !defines && tokens.get(position).is_some_and(|next| next.text == "(") {
            // Add the unit - Purpose: Call rules apply
            units.push(text_unit_value(UnitKind::Call, name, tokens[start].line, tokens[start].column));
        }
    }
}
