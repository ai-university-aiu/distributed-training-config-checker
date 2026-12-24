//! The report and its two forms.
// Import facts - Purpose: Listed in the report
use crate::facts::{Fact, FactValue};
// Import results - Purpose: Listed in the report
use crate::rules::RuleResult;
// Import serialization - Purpose: JSON output
use serde::Serialize;

// Derive serialization - Purpose: JSON output
#[derive(Serialize)]
// Define the structure called InputRecord - Purpose: What was read and how
pub struct InputRecord {
    // Field for the location - Purpose: As given
    pub location: String,
    // Field for the format - Purpose: Detected or forced
    pub format: String,
}

// Derive serialization - Purpose: JSON output
#[derive(Serialize)]
// Define the structure called Report - Purpose: The whole answer of one run
pub struct Report {
    // Field for the tool name - Purpose: Identify the producer
    pub tool: &'static str,
    // Field for the version - Purpose: Identify the rules
    pub version: &'static str,
    // Field for the status - Purpose: passed or failed
    pub status: &'static str,
    // Field for inputs - Purpose: What was read
    pub inputs: Vec<InputRecord>,
    // Field for facts - Purpose: With sources
    pub facts: Vec<Fact>,
    // Field for results - Purpose: One per rule
    pub results: Vec<RuleResult>,
}

// Define a function called report_clean - Purpose: Replace control characters so hostile text cannot steer a terminal
fn report_clean(text: &str) -> String {
    // Return the cleaned text - Purpose: Every control character becomes a question mark
    text.chars().map(|character| if character.is_control() { '?' } else { character }).collect()
}

// Define a function called report_value_text - Purpose: Spell a fact value
fn report_value_text(value: &FactValue) -> String {
    // Match the kind - Purpose: Plain spelling
    match value {
        // Spell a number - Purpose: Digits
        FactValue::Number(number) => number.to_string(),
        // Spell a text - Purpose: As read
        FactValue::Text(text) => text.clone(),
    }
}

// Define a function called report_render_json - Purpose: The machine readable form
pub fn report_render_json(report: &Report) -> String {
    // Return stable JSON - Purpose: Field order is fixed
    serde_json::to_string_pretty(report).map(|text| text + "\n").unwrap_or_default()
}

// Define a function called report_render_text - Purpose: The form for people
pub fn report_render_text(report: &Report) -> String {
    // Start with the verdict - Purpose: First thing read
    let mut text = format!("status: {}\n", report.status);
    // Loop block: each result that says something - Purpose: Failures and unknowns
    for result in report.results.iter().filter(|result| result.status != "not_applicable") {
        // Add one line - Purpose: Rule and reason
        text.push_str(&format!("{} {} ({}): {}\n", result.status, result.rule, result.severity, report_clean(&result.message)));
    }
    // Return the text - Purpose: Done
    text
}

// Define a function called report_render_explanation - Purpose: One rule with every fact
pub fn report_render_explanation(report: &Report, rule: &str, meaning: &str) -> String {
    // Start with the rule - Purpose: What it asks
    let mut text = format!("rule: {rule}\nmeaning: {meaning}\n");
    // Loop block: its results - Purpose: Status and reason
    for result in report.results.iter().filter(|result| result.rule == rule) {
        // Add the answer - Purpose: With reason
        text.push_str(&format!("status: {}\nseverity: {}\nmessage: {}\n", result.status, result.severity, report_clean(&result.message)));
    }
    // Head the facts - Purpose: Evidence
    text.push_str("facts:\n");
    // Loop block: each fact - Purpose: Name value and source
    for fact in &report.facts {
        // Add one fact - Purpose: Traceable
        text.push_str(&format!("  {} = {} from {}\n", report_clean(&fact.name), report_clean(&report_value_text(&fact.value)), report_clean(&fact.source)));
    }
    // Return the text - Purpose: Done
    text
}
