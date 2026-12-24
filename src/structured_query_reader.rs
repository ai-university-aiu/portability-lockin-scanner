// Import the unit types - Purpose: The shape the reader produces
use crate::text_unit::{text_unit_comment_words, text_unit_value, TextUnit, UnitKind, Word};

// Define a cursor over characters - Purpose: Track line and column while reading
pub struct Cursor {
    // The characters - Purpose: Index by position
    pub characters: Vec<char>,
    // The position - Purpose: The next character
    pub position: usize,
    // The line from one - Purpose: Report places
    pub line: usize,
    // The column from one - Purpose: Report places
    pub column: usize,
}

// Implement the cursor - Purpose: Shared by the hand-written scanners
impl Cursor {
    // Define a new cursor - Purpose: Start at the first character
    pub fn new(text: &str) -> Self {
        // Return it - Purpose: Lines and columns start at one
        Cursor { characters: text.chars().collect(), position: 0, line: 1, column: 1 }
    }
    // Define peeking ahead - Purpose: Look without moving
    pub fn peek(&self, ahead: usize) -> Option<char> {
        // Return the character there - Purpose: None past the end
        self.characters.get(self.position + ahead).copied()
    }
    // Define one step forward - Purpose: Keep line and column right
    pub fn step(&mut self) -> Option<char> {
        // Read the character - Purpose: None past the end
        let letter = self.peek(0)?;
        // Advance - Purpose: Consume it
        self.position += 1;
        // Count lines - Purpose: Report places
        if letter == '\n' {
            // New line - Purpose: Restart the column
            (self.line, self.column) = (self.line + 1, 1);
        } else {
            // Same line - Purpose: Advance the column
            self.column += 1;
        }
        // Return the character - Purpose: Hand it over
        Some(letter)
    }
    // Define reading to the end of the line - Purpose: Line comments
    pub fn rest_of_line(&mut self) -> String {
        // Start the text - Purpose: Collect
        let mut text = String::new();
        // Loop until the line ends - Purpose: Leave the line break in place
        while self.peek(0).is_some_and(|letter| letter != '\n') {
            // Collect the character - Purpose: Keep the comment text
            text.extend(self.step());
        }
        // Return the text - Purpose: The comment
        text
    }
    // Define reading a quoted body after its opening quote - Purpose: Strings in SQL and Python
    pub fn quoted_body(&mut self, quote: char, triple: bool, single_line: bool) -> Result<String, String> {
        // Remember the opening line - Purpose: Name it in errors
        let opened = self.line;
        // Start the body - Purpose: Collect
        let mut body = String::new();
        // Loop until the closing quote - Purpose: The file may end first
        loop {
            // Check for a closing quote - Purpose: One or three marks
            if self.peek(0) == Some(quote) && (!triple || (self.peek(1) == Some(quote) && self.peek(2) == Some(quote))) {
                // Consume the closing marks - Purpose: Leave the string
                for _ in 0..if triple { 3 } else { 1 } {
                    // Consume one - Purpose: Advance
                    self.step();
                }
                // Return the body - Purpose: Finished
                return Ok(body);
            }
            // Read the next character - Purpose: Fail at the end of the file
            let letter = self.step().ok_or_else(|| format!("a string opened on line {opened} is not closed"))?;
            // Refuse a broken single-line string - Purpose: Such a string cannot cross lines
            if letter == '\n' && single_line && !triple {
                // Return the refusal - Purpose: Never skip silently
                return Err(format!("a string opened on line {opened} is not closed"));
            }
            // Keep the character - Purpose: Part of the value
            body.push(letter);
            // Keep an escaped character - Purpose: An escaped quote does not close the string
            if letter == '\\' {
                // Add the next character - Purpose: Consume it with its backslash
                body.extend(self.step());
            }
        }
    }
}

// Define a function called structured_query_reader_read - Purpose: Turn SQL text into statement, string and comment units
pub fn structured_query_reader_read(text: &str) -> Result<Vec<TextUnit>, String> {
    // Start the cursor and lists - Purpose: One pass over the text
    let (mut cursor, mut units, mut words) = (Cursor::new(text), Vec::new(), Vec::<Word>::new());
    // Loop over the text - Purpose: One token per turn
    while let Some(letter) = cursor.peek(0) {
        // Remember the place - Purpose: Tokens report where they start
        let (line, column) = (cursor.line, cursor.column);
        // Test for a hash comment - Purpose: A hash starting a line or followed by a space is a comment, otherwise it may name a temporary table
        let hash = letter == '#' && (words.last().is_none_or(|word| word.line != line) || cursor.peek(1).is_none_or(char::is_whitespace));
        // Choose by the first character - Purpose: Comments, strings, names, punctuation
        if (letter == '-' && cursor.peek(1) == Some('-')) || hash {
            // Read the line comment - Purpose: Keep it apart from code
            let body = cursor.rest_of_line();
            // Add the unit - Purpose: Matched only on request
            units.push(TextUnit { words: text_unit_comment_words(&body, line, column), ..text_unit_value(UnitKind::StructuredQueryComment, body, line, column) });
        // Otherwise test for a block comment - Purpose: It may span lines
        } else if letter == '/' && cursor.peek(1) == Some('*') {
            // Start the block comment - Purpose: Collect its text
            let mut body = String::new();
            // Consume the opening marks - Purpose: They are not part of the text
            cursor.step();
            // Consume the second mark - Purpose: They are not part of the text
            cursor.step();
            // Loop to the closing marks - Purpose: The file may end first
            while !(cursor.peek(0) == Some('*') && cursor.peek(1) == Some('/')) {
                // Collect or fail - Purpose: Never skip silently
                body.push(cursor.step().ok_or_else(|| format!("a comment opened on line {line} is not closed"))?);
            }
            // Consume the closing marks - Purpose: Leave the comment
            cursor.step();
            // Consume the second mark - Purpose: Leave the comment
            cursor.step();
            // Add the unit - Purpose: Matched only on request
            units.push(TextUnit { words: text_unit_comment_words(&body, line, column + 2), ..text_unit_value(UnitKind::StructuredQueryComment, body, line, column) });
        // Otherwise test for a quote - Purpose: Strings are data
        } else if letter == '\'' || letter == '"' {
            // Test for a triple quote - Purpose: Some dialects use three marks
            let triple = cursor.peek(1) == Some(letter) && cursor.peek(2) == Some(letter);
            // Consume the opening marks - Purpose: They are not part of the value
            for _ in 0..if triple { 3 } else { 1 } {
                // Consume one - Purpose: Advance
                cursor.step();
            }
            // Read the body - Purpose: The string value
            let body = cursor.quoted_body(letter, triple, false)?;
            // Add the unit - Purpose: Address rules apply to it
            units.push(text_unit_value(UnitKind::Text, body, line, column));
        // Otherwise test for a quoted name - Purpose: It is never a keyword
        } else if letter == '`' || (letter == '[' && structured_query_reader_bracket_is_name(&cursor)) {
            // Consume the opening mark - Purpose: A quoted name follows
            cursor.step();
            // Read the name - Purpose: Never treat it as a keyword
            let name = cursor.quoted_body(if letter == '[' { ']' } else { '`' }, false, false)?;
            // Add the word - Purpose: Part of the statement
            words.push(Word { text: name, line, column, quoted: true });
        // Otherwise test for a word - Purpose: Keywords and names
        } else if letter.is_alphanumeric() || letter == '_' || letter == '@' || letter == '#' {
            // Start the name - Purpose: Collect
            let mut name = String::new();
            // Loop over name characters - Purpose: Keep the word whole
            while cursor.peek(0).is_some_and(|next| next.is_alphanumeric() || next == '_' || next == '@' || (name.is_empty() && next == '#')) {
                // Collect - Purpose: Grow the word
                name.extend(cursor.step());
            }
            // Add the word - Purpose: Part of the statement
            words.push(Word { text: name, line, column, quoted: false });
        } else {
            // Consume the punctuation - Purpose: Spaces and marks
            cursor.step();
            // Close the statement at a semicolon - Purpose: Sequences never cross statements
            if letter == ';' {
                // Add the statement - Purpose: Hand it to matching
                structured_query_reader_close(&mut units, &mut words);
            // Otherwise keep any visible mark - Purpose: Spaces carry nothing
            } else if !letter.is_whitespace() {
                // Keep the mark as a word - Purpose: Function calls need dots and brackets
                words.push(Word { text: letter.to_string(), line, column, quoted: false });
            }
        }
    }
    // Close the last statement - Purpose: A file need not end with a semicolon
    structured_query_reader_close(&mut units, &mut words);
    // Return the units - Purpose: Finished
    Ok(units)
}

// Define a function called structured_query_reader_close - Purpose: Turn collected words into one statement unit
fn structured_query_reader_close(units: &mut Vec<TextUnit>, words: &mut Vec<Word>) {
    // Skip an empty statement - Purpose: Nothing to match
    if let Some((line, column)) = words.first().map(|word| (word.line, word.column)) {
        // Add the unit and empty the list - Purpose: Start the next statement fresh
        units.push(TextUnit { words: std::mem::take(words), ..text_unit_value(UnitKind::Statement, String::new(), line, column) });
    }
}

// Define a function called structured_query_reader_bracket_is_name - Purpose: Tell a bracketed name from the start of a list
fn structured_query_reader_bracket_is_name(cursor: &Cursor) -> bool {
    // A name starts with a letter, underscore or hash and closes on the same line without quotes or commas - Purpose: Lists hold those marks
    cursor.peek(1).is_some_and(|next| next.is_alphabetic() || next == '_' || next == '#') && cursor.characters[cursor.position + 1..].iter().find(|&&mark| matches!(mark, ']' | '\'' | '"' | ',' | '\n' | '[')) == Some(&']')
}
