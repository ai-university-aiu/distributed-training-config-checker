//! A fact is one value read from one source.
// Import serialization - Purpose: Facts appear in the report
use serde::Serialize;

// Derive the usual traits - Purpose: Compare and print
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
// Serialize the bare value - Purpose: Simple JSON
#[serde(untagged)]
// Define the fact value kinds - Purpose: Numbers and names
pub enum FactValue {
    // A whole number - Purpose: Counts and sizes
    Number(u64),
    // A text - Purpose: Names and addresses
    Text(String),
}

// Derive the usual traits - Purpose: Compare and print
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
// Define the structure called Fact - Purpose: Name, value and origin
pub struct Fact {
    // Field for the name - Purpose: Which thing
    pub name: String,
    // Field for the value - Purpose: What was read
    pub value: FactValue,
    // Field for the source - Purpose: Where it was read
    pub source: String,
}

// Derive an empty default - Purpose: Start with no facts
#[derive(Default)]
// Define the structure called FactSet - Purpose: All facts of one run
pub struct FactSet {
    // Field for the facts - Purpose: In reading order
    pub facts: Vec<Fact>,
}

// Add behavior to the fact set - Purpose: Simple queries for the rules
impl FactSet {
    // Define a function called facts_add_number - Purpose: Record a count
    pub fn facts_add_number(&mut self, name: &str, value: u64, source: &str) {
        // Add the fact - Purpose: Keep the origin
        self.facts.push(Fact { name: name.into(), value: FactValue::Number(value), source: source.into() });
    }
    // Define a function called facts_add_text - Purpose: Record a name
    pub fn facts_add_text(&mut self, name: &str, value: &str, source: &str) {
        // Add the fact - Purpose: Keep the origin
        self.facts.push(Fact { name: name.into(), value: FactValue::Text(value.into()), source: source.into() });
    }
    // Define a function called facts_numbers - Purpose: List the numbers of a name with their sources
    pub fn facts_numbers(&self, name: &str) -> Vec<(u64, &str)> {
        // Return matching numbers - Purpose: Keep order
        self.facts.iter().filter(|fact| fact.name == name).filter_map(|fact| match fact.value { FactValue::Number(value) => Some((value, fact.source.as_str())), FactValue::Text(_) => None }).collect()
    }
    // Define a function called facts_texts - Purpose: List the texts of a name with their sources
    pub fn facts_texts(&self, name: &str) -> Vec<(&str, &str)> {
        // Return matching texts - Purpose: Keep order
        self.facts.iter().filter(|fact| fact.name == name).filter_map(|fact| match &fact.value { FactValue::Text(value) => Some((value.as_str(), fact.source.as_str())), FactValue::Number(_) => None }).collect()
    }
    // Define a function called facts_agreed_number - Purpose: Give a number only when all sources agree
    pub fn facts_agreed_number(&self, name: &str) -> Option<u64> {
        // Collect them - Purpose: All sources
        let numbers = self.facts_numbers(name);
        // Take the first - Purpose: None when absent
        let first = numbers.first()?.0;
        // Return it if unanimous - Purpose: Never pick a side
        numbers.iter().all(|(value, _)| *value == first).then_some(first)
    }
}
