//! A tiny whole number arithmetic evaluator for the team declared world size.
// List allowed names - Purpose: Nothing else
pub const FORMULA_NAMES: [&str; 3] = ["node_count", "processes_per_node", "accelerators_per_node"];
// Limit the length - Purpose: Bounds recursion
pub const MAXIMUM_FORMULA_LENGTH: usize = 200;

// Define a function called formula_evaluate - Purpose: Give the value, nothing when a name is unknown, or an error for bad syntax
pub fn formula_evaluate(text: &str, lookup: &dyn Fn(&str) -> Option<u64>) -> Result<Option<u64>, String> {
    // Conditional block: refuse long formulas - Purpose: Bound the work
    if text.len() > MAXIMUM_FORMULA_LENGTH {
        // Return the refusal - Purpose: Configuration error
        return Err("the formula is too long".into());
    }
    // Separate the marks - Purpose: Easy splitting
    let spaced = ['+', '-', '*', '/', '(', ')'].iter().fold(text.to_string(), |current, mark| current.replace(*mark, &format!(" {mark} ")));
    // Split the words - Purpose: Tokens
    let words: Vec<&str> = spaced.split_whitespace().collect();
    // Start at the first token - Purpose: Cursor
    let mut position = 0;
    // Evaluate - Purpose: Lowest precedence first
    let value = formula_sum(&words, &mut position, lookup)?;
    // Conditional block: leftover tokens - Purpose: Refuse bad syntax
    if position != words.len() {
        // Return the refusal - Purpose: Configuration error
        return Err(format!("unexpected {:?} in the formula", words[position]));
    }
    // Return the value - Purpose: Done
    Ok(value)
}

// Define a function called formula_sum - Purpose: Handle plus and minus
fn formula_sum(words: &[&str], position: &mut usize, lookup: &dyn Fn(&str) -> Option<u64>) -> Result<Option<u64>, String> {
    // Read the first term - Purpose: Higher precedence
    let mut left = formula_product(words, position, lookup)?;
    // Loop block: more terms - Purpose: Left to right
    while let Some(&mark @ ("+" | "-")) = words.get(*position) {
        // Skip the mark - Purpose: Read the next term
        *position += 1;
        // Read the term - Purpose: Higher precedence
        let right = formula_product(words, position, lookup)?;
        // Combine safely - Purpose: Overflow is unknown
        left = left.zip(right).and_then(|(a, b)| if mark == "+" { a.checked_add(b) } else { a.checked_sub(b) });
    }
    // Return the sum - Purpose: Done
    Ok(left)
}

// Define a function called formula_product - Purpose: Handle times and divide
fn formula_product(words: &[&str], position: &mut usize, lookup: &dyn Fn(&str) -> Option<u64>) -> Result<Option<u64>, String> {
    // Read the first factor - Purpose: Highest precedence
    let mut left = formula_atom(words, position, lookup)?;
    // Loop block: more factors - Purpose: Left to right
    while let Some(&mark @ ("*" | "/")) = words.get(*position) {
        // Skip the mark - Purpose: Read the next factor
        *position += 1;
        // Read the factor - Purpose: Highest precedence
        let right = formula_atom(words, position, lookup)?;
        // Combine safely - Purpose: Division by zero is unknown
        left = left.zip(right).and_then(|(a, b)| if mark == "*" { a.checked_mul(b) } else { a.checked_div(b) });
    }
    // Return the product - Purpose: Done
    Ok(left)
}

// Define a function called formula_atom - Purpose: Read a number, a name or a bracketed sum
fn formula_atom(words: &[&str], position: &mut usize, lookup: &dyn Fn(&str) -> Option<u64>) -> Result<Option<u64>, String> {
    // Take the token - Purpose: Must exist
    let word = *words.get(*position).ok_or("the formula ends too soon")?;
    // Consume it - Purpose: Advance
    *position += 1;
    // Conditional block: a bracketed sum - Purpose: Grouping
    if word == "(" {
        // Evaluate inside - Purpose: Recurse
        let value = formula_sum(words, position, lookup)?;
        // Conditional block: require the closing bracket - Purpose: Syntax check
        if words.get(*position) != Some(&")") {
            // Return the refusal - Purpose: Configuration error
            return Err("a bracket is not closed".into());
        }
        // Consume the bracket - Purpose: Advance
        *position += 1;
        // Return the value - Purpose: Done
        return Ok(value);
    }
    // Conditional block: a known name - Purpose: Read its fact
    if FORMULA_NAMES.contains(&word) {
        // Return the fact - Purpose: Unknown stays unknown
        return Ok(lookup(word));
    }
    // Return the number - Purpose: Anything else is refused
    word.parse().map(Some).map_err(|_| format!("unknown word {word:?} in the formula"))
}
