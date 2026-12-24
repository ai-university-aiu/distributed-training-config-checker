//! Strict reading of JSON and YAML: no duplicate keys, no aliases, bounded nesting.
// Import the error types - Purpose: Report bad documents
use crate::error_model::{CheckerError, Outcome};
// Import the visiting traits - Purpose: Watch every key while parsing
use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
// Import the value tree - Purpose: One shape for both languages
use serde_json::{Map, Value};
// Import the event parser - Purpose: See every key and alias
use yaml_rust2::{parser::{Event, Parser}, scanner::TScalarStyle};

// Limit nesting - Purpose: Stop stack exhaustion
pub const MAXIMUM_DEPTH: usize = 64;
// Limit node count - Purpose: Stop memory exhaustion
const MAXIMUM_NODES: usize = 200_000;

// Define the structure called Seed - Purpose: Carry depth and the duplicate message through the parse
struct Seed<'a> {
    // Field for depth - Purpose: Enforce the limit
    depth: usize,
    // Field for the problem - Purpose: Keep our own error kind
    problem: &'a mut Option<CheckerError>,
}

// Implement the seed - Purpose: Start a visit at a depth
impl<'de> DeserializeSeed<'de> for Seed<'_> {
    // Produce a value tree - Purpose: Same shape as serde_json
    type Value = Value;
    // Define a function called deserialize - Purpose: Hand control to the visitor
    fn deserialize<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        // Visit any kind - Purpose: JSON is self describing
        deserializer.deserialize_any(self)
    }
}

// Implement the visitor - Purpose: Build the tree while checking it
impl<'de> Visitor<'de> for Seed<'_> {
    // Produce a value tree - Purpose: Same shape as serde_json
    type Value = Value;
    // Define a function called expecting - Purpose: Describe what was wanted
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        // Write the description - Purpose: Used in errors
        formatter.write_str("a JSON value")
    }
    // Define booleans - Purpose: Keep them
    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        // Return the boolean - Purpose: No change
        Ok(Value::from(value))
    }
    // Define signed numbers - Purpose: Keep them
    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        // Return the number - Purpose: No change
        Ok(Value::from(value))
    }
    // Define unsigned numbers - Purpose: Keep them
    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        // Return the number - Purpose: No change
        Ok(Value::from(value))
    }
    // Define decimal numbers - Purpose: Keep them
    fn visit_f64<E>(self, value: f64) -> Result<Value, E> {
        // Return the number - Purpose: No change
        Ok(Value::from(value))
    }
    // Define text - Purpose: Keep it
    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        // Return the text - Purpose: No change
        Ok(Value::from(value))
    }
    // Define null - Purpose: Keep it
    fn visit_unit<E>(self) -> Result<Value, E> {
        // Return null - Purpose: No change
        Ok(Value::Null)
    }
    // Define arrays - Purpose: Check depth and visit items
    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Conditional block: refuse deep nesting - Purpose: Enforce the limit
        if self.depth >= MAXIMUM_DEPTH {
            // Return the refusal - Purpose: Unreadable input
            return Err(serde::de::Error::custom("nesting is deeper than the limit"));
        }
        // Create the list - Purpose: Collect items
        let mut items = Vec::new();
        // Loop block: visit each item - Purpose: Build the array
        while let Some(item) = access.next_element_seed(Seed { depth: self.depth + 1, problem: &mut *self.problem })? {
            // Add the item - Purpose: Keep order
            items.push(item);
        }
        // Return the array - Purpose: Done
        Ok(Value::Array(items))
    }
    // Define objects - Purpose: Refuse duplicate keys
    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Conditional block: refuse deep nesting - Purpose: Enforce the limit
        if self.depth >= MAXIMUM_DEPTH {
            // Return the refusal - Purpose: Unreadable input
            return Err(serde::de::Error::custom("nesting is deeper than the limit"));
        }
        // Create the object - Purpose: Collect members
        let mut object = Map::new();
        // Loop block: visit each member - Purpose: Build the object
        while let Some(key) = access.next_key::<String>()? {
            // Read the value - Purpose: One level deeper
            let value = access.next_value_seed(Seed { depth: self.depth + 1, problem: &mut *self.problem })?;
            // Conditional block: a repeated key - Purpose: Two readers could disagree on which wins
            if object.insert(key.clone(), value).is_some() {
                // Remember the kind - Purpose: Exit code two
                *self.problem = Some(CheckerError::Configuration(format!("the key {key:?} is repeated")));
                // Stop parsing - Purpose: The problem is recorded
                return Err(serde::de::Error::custom("repeated key"));
            }
        }
        // Return the object - Purpose: Done
        Ok(Value::Object(object))
    }
}

// Define a function called document_parse_json with text and a location - Purpose: Read strict JSON
pub fn document_parse_json(text: &str, location: &str) -> Outcome<Value> {
    // Hold our own error - Purpose: Duplicate keys
    let mut problem = None;
    // Create the parser - Purpose: Standard library of choice
    let mut deserializer = serde_json::Deserializer::from_str(text);
    // Parse and require the end - Purpose: Refuse trailing content
    let parsed = Seed { depth: 0, problem: &mut problem }.deserialize(&mut deserializer).and_then(|value| deserializer.end().map(|()| value));
    // Match the outcome - Purpose: Prefer our own error kind
    match parsed {
        // Return the tree - Purpose: Success
        Ok(value) => Ok(value),
        // Return the error - Purpose: Name the file
        Err(error) => Err(problem.unwrap_or_else(|| CheckerError::Unreadable(format!("{location} is not readable JSON: {error}")))),
    }
}

// Define a function called document_yaml_scalar with text and style - Purpose: Give a plain scalar its type
fn document_yaml_scalar(text: String, style: TScalarStyle) -> Value {
    // Conditional block: quoted text stays text - Purpose: Respect the author
    if style != TScalarStyle::Plain {
        // Return the text - Purpose: No typing
        return Value::String(text);
    }
    // Match the plain spellings - Purpose: Follow the YAML core schema
    match text.as_str() {
        // Return null - Purpose: Core schema
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        // Return true - Purpose: Core schema
        "true" | "True" | "TRUE" => Value::Bool(true),
        // Return false - Purpose: Core schema
        "false" | "False" | "FALSE" => Value::Bool(false),
        // Return a whole number or text - Purpose: Large or decimal values stay text and are refused later
        _ => text.parse::<i64>().map(Value::from).unwrap_or(Value::String(text)),
    }
}

// Define a function called document_yaml_node - Purpose: Build one node from the event stream
fn document_yaml_node(parser: &mut Parser<std::str::Chars>, event: Event, depth: usize, nodes: &mut usize, location: &str) -> Outcome<Value> {
    // Count the node - Purpose: Enforce the limit
    *nodes += 1;
    // Conditional block: refuse huge or deep documents - Purpose: Bound memory and stack
    if depth > MAXIMUM_DEPTH || *nodes > MAXIMUM_NODES {
        // Return the refusal - Purpose: Exit code three
        return Err(CheckerError::Unreadable(format!("{location} is nested too deeply or is too large")));
    }
    // Build the parse error - Purpose: Name the file
    let broken = |error: yaml_rust2::ScanError| CheckerError::Unreadable(format!("{location} is not readable YAML: {error}"));
    // Match the event - Purpose: Handle each node kind
    match event {
        // Return the scalar - Purpose: Typed
        Event::Scalar(text, style, 0, _) => Ok(document_yaml_scalar(text, style)),
        // A sequence - Purpose: Build an array
        Event::SequenceStart(0, _) => {
            // Create the list - Purpose: Collect items
            let mut items = Vec::new();
            // Loop block: read until the end - Purpose: Build the array
            loop {
                // Read the next event - Purpose: Item or end
                let next = parser.next_token().map_err(broken)?.0;
                // Conditional block: end of the list - Purpose: Leave the loop
                if next == Event::SequenceEnd {
                    // Return the array - Purpose: Done
                    return Ok(Value::Array(items));
                }
                // Add the item - Purpose: Recurse
                items.push(document_yaml_node(parser, next, depth + 1, nodes, location)?);
            }
        }
        // A mapping - Purpose: Build an object
        Event::MappingStart(0, _) => {
            // Create the object - Purpose: Collect members
            let mut object = Map::new();
            // Loop block: read until the end - Purpose: Build the object
            loop {
                // Read the key event - Purpose: Key or end
                let next = parser.next_token().map_err(broken)?.0;
                // Conditional block: end of the mapping - Purpose: Leave the loop
                if next == Event::MappingEnd {
                    // Return the object - Purpose: Done
                    return Ok(Value::Object(object));
                }
                // Match the key - Purpose: Only text keys are meaningful
                let key = match document_yaml_node(parser, next, depth + 1, nodes, location)? {
                    // Use the text - Purpose: Normal key
                    Value::String(text) => text,
                    // Spell other scalars - Purpose: Keys such as numbers
                    other => other.to_string(),
                };
                // Read the value event - Purpose: Follows the key
                let next = parser.next_token().map_err(broken)?.0;
                // Build the value - Purpose: Recurse
                let value = document_yaml_node(parser, next, depth + 1, nodes, location)?;
                // Conditional block: a repeated key - Purpose: Refuse ambiguity
                if object.insert(key.clone(), value).is_some() {
                    // Return the refusal - Purpose: Exit code two
                    return Err(CheckerError::Configuration(format!("{location} repeats the key {key:?}")));
                }
            }
        }
        // Refuse anchors and aliases - Purpose: No expansion bombs
        _ => Err(CheckerError::Configuration(format!("{location} uses a YAML anchor or alias, which is refused"))),
    }
}

// Define a function called document_parse_yaml with text and a location - Purpose: Read one strict YAML document
pub fn document_parse_yaml(text: &str, location: &str) -> Outcome<Value> {
    // Build the parse error - Purpose: Name the file
    let broken = |error: yaml_rust2::ScanError| CheckerError::Unreadable(format!("{location} is not readable YAML: {error}"));
    // Conditional block: refuse deep bracket nesting before parsing - Purpose: The parser itself must never recurse deeply
    if document_bracket_depth(text) > MAXIMUM_DEPTH {
        // Return the refusal - Purpose: Exit code three
        return Err(CheckerError::Unreadable(format!("{location} is nested too deeply")));
    }
    // Create the parser - Purpose: Event by event
    let mut parser = Parser::new_from_str(text);
    // Start the node count - Purpose: Enforce the limit
    let mut nodes = 0;
    // Hold the document - Purpose: At most one
    let mut found = None;
    // Loop block: read the stream - Purpose: Find the single document
    loop {
        // Match the next event - Purpose: Skip markers and build content
        match parser.next_token().map_err(broken)?.0 {
            // Stop at the end - Purpose: Stream finished
            Event::StreamEnd => break,
            // Skip markers - Purpose: No content
            Event::StreamStart | Event::DocumentStart | Event::DocumentEnd | Event::Nothing => {}
            // Any content event - Purpose: It starts the document
            event => {
                // Conditional block: a second document - Purpose: Only one would be read silently
                if found.is_some() {
                    // Return the refusal - Purpose: Exit code two
                    return Err(CheckerError::Configuration(format!("{location} holds more than one document")));
                }
                // Build the document - Purpose: Keep it
                found = Some(document_yaml_node(&mut parser, event, 0, &mut nodes, location)?);
            }
        }
    }
    // Return the document - Purpose: Empty input is unreadable
    found.ok_or_else(|| CheckerError::Unreadable(format!("{location} is empty")))
}

// Define a function called document_bracket_depth with text - Purpose: Measure how deeply brackets nest
fn document_bracket_depth(text: &str) -> usize {
    // Start the counters - Purpose: Current and largest
    let (mut depth, mut deepest) = (0usize, 0usize);
    // Loop block: walk the characters - Purpose: Count brackets
    for character in text.chars() {
        // Match brackets - Purpose: Open raises and close lowers
        match character {
            // Raise the depth - Purpose: Opening bracket
            '[' | '{' => depth += 1,
            // Lower the depth - Purpose: Closing bracket
            ']' | '}' => depth = depth.saturating_sub(1),
            // Ignore others - Purpose: Not a bracket
            _ => {}
        }
        // Remember the largest - Purpose: Result
        deepest = deepest.max(depth);
    }
    // Return the largest - Purpose: Used by the limit
    deepest
}

// Define a function called document_parse with text and a location - Purpose: Choose JSON or YAML by the first character
pub fn document_parse(text: &str, location: &str) -> Outcome<Value> {
    // Conditional block: braces and brackets mean JSON - Purpose: JSON has stricter rules
    if text.trim_start().starts_with(['{', '[']) {
        // Return the JSON tree - Purpose: Strict path
        return document_parse_json(text, location);
    }
    // Return the YAML tree - Purpose: Everything else
    document_parse_yaml(text, location)
}
