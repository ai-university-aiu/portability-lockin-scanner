// Derive common behaviors - Purpose: Words are copied into findings
#[derive(Debug, Clone, PartialEq, Eq)]
// Define one word with its place - Purpose: Findings need a line and column
pub struct Word {
    // The text - Purpose: What is compared
    pub text: String,
    // The line from one - Purpose: Point at the source
    pub line: usize,
    // The column from one - Purpose: Point at the source
    pub column: usize,
    // Whether it was quoted as a name - Purpose: A quoted name is never a keyword
    pub quoted: bool,
}

// Derive common behaviors - Purpose: Kinds are compared
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the unit kinds - Purpose: Each rule applies to some kinds only
pub enum UnitKind {
    // One SQL statement - Purpose: Sequences and functions
    Statement,
    // One string value - Purpose: Addresses and images
    Text,
    // A SQL comment - Purpose: Matched only on request
    StructuredQueryComment,
    // A YAML comment - Purpose: Matched only on request
    PipelineComment,
    // A Python comment - Purpose: Matched only on request
    PythonComment,
    // A YAML key path - Purpose: Pipeline settings
    KeyPath,
    // An imported name - Purpose: Vendor libraries
    Import,
    // A called name - Purpose: Vendor functions
    Call,
    // A notebook magic - Purpose: Vendor shortcuts
    Magic,
}

// Derive common behaviors - Purpose: Units are compared in tests
#[derive(Debug, Clone, PartialEq, Eq)]
// Define one piece of a file - Purpose: The one shape every reader produces
pub struct TextUnit {
    // The kind - Purpose: Choose the rules
    pub kind: UnitKind,
    // The words of a statement or comment - Purpose: Sequence matching
    pub words: Vec<Word>,
    // The value of a string or name - Purpose: Name matching
    pub value: String,
    // The keys leading to a YAML key - Purpose: Path matching
    pub key_path: Vec<String>,
    // The line from one - Purpose: Point at the source
    pub line: usize,
    // The column from one - Purpose: Point at the source
    pub column: usize,
    // The notebook cell from one - Purpose: Point at the cell
    pub cell: Option<usize>,
}

// Define a function called text_unit_value - Purpose: Build a unit that holds one value
pub fn text_unit_value(kind: UnitKind, value: String, line: usize, column: usize) -> TextUnit {
    // Return the unit - Purpose: Other members start empty
    TextUnit { kind, words: Vec::new(), value, key_path: Vec::new(), line, column, cell: None }
}

// Define a function called text_unit_comment_words - Purpose: Split comment text into placed words
pub fn text_unit_comment_words(text: &str, line: usize, column: usize) -> Vec<Word> {
    // Start the list and the place - Purpose: Walk the text once
    let (mut words, mut current_line, mut current_column) = (Vec::<Word>::new(), line, column);
    // Start the pending word flag - Purpose: Know when to begin a new word
    let mut open = false;
    // Loop over the characters - Purpose: Letters, digits and underscores form words
    for letter in text.chars() {
        // Extend or start a word - Purpose: Keep words whole
        if letter.is_alphanumeric() || letter == '_' {
            // Start a new word when none is open - Purpose: Remember where it began
            if !open {
                // Add the empty word - Purpose: Letters are added below
                words.push(Word { text: String::new(), line: current_line, column: current_column, quoted: false });
            }
            // Add the letter - Purpose: Grow the word
            if let Some(word) = words.last_mut() {
                // Append it - Purpose: Keep the spelling
                word.text.push(letter);
            }
            // Mark the word open - Purpose: The next letter joins it
            open = true;
        } else {
            // Close the word - Purpose: Punctuation separates words
            open = false;
        }
        // Move to the next line or column - Purpose: Track the place
        if letter == '\n' {
            // New line - Purpose: Restart the column
            (current_line, current_column) = (current_line + 1, 1);
        } else {
            // Same line - Purpose: Advance
            current_column += 1;
        }
    }
    // Return the words - Purpose: Ready for matching
    words
}
