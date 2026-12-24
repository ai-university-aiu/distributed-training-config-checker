//! Reads Python training code as a flat list of words; nothing is imported or run, and nothing recurses.
// Import the error types - Purpose: Report unreadable code
use crate::error_model::{CheckerError, Outcome};
// Import the fact set - Purpose: Scanner fills it
use crate::facts::FactSet;

// List TensorFlow strategies - Purpose: Recognized by name
pub const STRATEGY_NAMES: [&str; 7] = ["MirroredStrategy", "MultiWorkerMirroredStrategy", "TPUStrategy", "ParameterServerStrategy", "CentralStorageStrategy", "OneDeviceStrategy", "ExperimentalParameterServerStrategy"];

// Define a function called code_reader_words - Purpose: Split code into identifiers and punctuation, skipping comments and strings
pub fn code_reader_words(text: &str, location: &str) -> Outcome<Vec<String>> {
    // Index the characters - Purpose: Look ahead cheaply
    let characters: Vec<char> = text.chars().collect();
    // Collect words - Purpose: Result
    let mut words = Vec::new();
    // Start at the beginning - Purpose: Single pass
    let mut index = 0;
    // Loop block: walk the text - Purpose: Classify each position
    while index < characters.len() {
        // Take the character - Purpose: Decide its kind
        let character = characters[index];
        // Conditional block: comments run to the end of the line - Purpose: Words there do not count
        if character == '#' {
            // Loop block: skip the comment - Purpose: Stop at the newline
            while index < characters.len() && characters[index] != '\n' {
                // Advance - Purpose: Inside the comment
                index += 1;
            }
        // Else a quoted string - Purpose: Words inside strings do not count
        } else if character == '"' || character == '\'' {
            // Detect triple quotes - Purpose: They span lines
            let triple = characters.get(index + 1) == Some(&character) && characters.get(index + 2) == Some(&character);
            // Choose the quote width - Purpose: Opening and closing
            let width = if triple { 3 } else { 1 };
            // Skip the opening - Purpose: Now inside
            index += width;
            // Loop block: find the closing quote - Purpose: Skip escapes
            loop {
                // Conditional block: the string never closes - Purpose: Refuse broken code
                if index >= characters.len() || (!triple && characters[index] == '\n') {
                    // Return the refusal - Purpose: Exit code three
                    return Err(CheckerError::Unreadable(format!("{location} has a string that is never closed")));
                }
                // Conditional block: the closing quote - Purpose: Leave the string
                if characters[index] == character && (!triple || (characters.get(index + 1) == Some(&character) && characters.get(index + 2) == Some(&character))) {
                    // Skip the closing - Purpose: Outside again
                    index += width;
                    // Stop searching - Purpose: Done
                    break;
                }
                // Advance past escapes - Purpose: A quoted quote does not close
                index += if characters[index] == '\\' { 2 } else { 1 };
            }
        // Else an identifier or number - Purpose: Keep it as one word
        } else if character.is_alphanumeric() || character == '_' {
            // Remember the start - Purpose: Word boundary
            let start = index;
            // Loop block: extend the word - Purpose: Collect the identifier
            while index < characters.len() && (characters[index].is_alphanumeric() || characters[index] == '_') {
                // Advance - Purpose: Still in the word
                index += 1;
            }
            // Keep the word - Purpose: Identifier or number
            words.push(characters[start..index].iter().collect());
        } else {
            // Conditional block: keep punctuation that is not space - Purpose: Calls are a name then a parenthesis
            if !character.is_whitespace() {
                // Keep the mark - Purpose: One per word
                words.push(character.to_string());
            }
            // Advance - Purpose: Next position
            index += 1;
        }
    }
    // Return the words - Purpose: Done
    Ok(words)
}

// Define a function called code_reader_scan - Purpose: Turn one code file into facts
pub fn code_reader_scan(facts: &mut FactSet, text: &str, location: &str) -> Outcome<()> {
    // Split the code - Purpose: No execution
    let words = code_reader_words(text, location)?;
    // Test for a call - Purpose: Name then parenthesis
    let called = |name: &str| words.windows(2).any(|pair| pair[0] == name && pair[1] == "(");
    // Mark scanned code - Purpose: Rules need it
    facts.facts_add_text("code", "present", location);
    // Loop block: each strategy name - Purpose: Record the ones constructed
    for name in STRATEGY_NAMES.iter().filter(|name| called(name)) {
        // Record it - Purpose: Source kept
        facts.facts_add_text("code_strategy", name.trim_start_matches("Experimental"), location);
    }
    // Loop block: the three behaviors - Purpose: Loop, fit and dataset distribution
    for (name, present) in [("code_custom_loop", called("GradientTape") || called("apply_gradients")), ("code_fit", called("fit")), ("code_distributes", called("experimental_distribute_dataset") || called("distribute_datasets_from_function") || called("experimental_distribute_datasets_from_function"))] {
        // Conditional block: present - Purpose: Record it
        if present {
            // Record it - Purpose: Source kept
            facts.facts_add_text(name, "yes", location);
        }
    }
    // Return success - Purpose: Done
    Ok(())
}
