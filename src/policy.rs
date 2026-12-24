//! The optional team policy file.
// Import strict parsing - Purpose: Same limits as inputs
use crate::document::document_parse;
// Import the error types - Purpose: Report bad policies
use crate::error_model::{CheckerError, Outcome};
// Import the evaluator - Purpose: Check the syntax early
use crate::formula::formula_evaluate;
// Import the rule names - Purpose: Refuse unknown rules
use crate::rules::RULE_NAMES;
// Import deserialization - Purpose: Strict structure
use serde::Deserialize;
// Import ordered maps - Purpose: Deterministic order
use std::collections::BTreeMap;

// Derive an empty default - Purpose: No policy file
#[derive(Default, Deserialize)]
// Refuse unknown keys - Purpose: A misspelling must not pass silently
#[serde(deny_unknown_fields)]
// Define the structure called Policy - Purpose: Team settings
pub struct Policy {
    // Allow absence - Purpose: Optional
    #[serde(default)]
    // Field for disabled rules - Purpose: Skipped but shown
    pub disabled_rules: Vec<String>,
    // Allow absence - Purpose: Optional
    #[serde(default)]
    // Field for required rules - Purpose: Unknown then fails
    pub required_rules: Vec<String>,
    // Allow absence - Purpose: Optional
    #[serde(default)]
    // Field for severity - Purpose: error or warning
    pub severity: BTreeMap<String, String>,
    // Allow absence - Purpose: Optional
    #[serde(default)]
    // Field for extra task types - Purpose: Unusual launchers
    pub additional_task_types: Vec<String>,
    // Allow absence - Purpose: Optional
    #[serde(default)]
    // Field for the formula - Purpose: Replaces the product
    pub world_size_formula: Option<String>,
}

// Define a function called policy_parse - Purpose: Read and validate a policy
pub fn policy_parse(text: &str, location: &str) -> Outcome<Policy> {
    // Build the error - Purpose: Exit code two
    let fail = |what: String| CheckerError::Configuration(format!("{location}: {what}"));
    // Parse strictly - Purpose: Unknown keys refused
    let policy: Policy = serde_json::from_value(document_parse(text, location)?).map_err(|error| fail(error.to_string()))?;
    // Gather rule names - Purpose: All places
    let mut named = policy.disabled_rules.iter().chain(&policy.required_rules).chain(policy.severity.keys());
    // Conditional block: an unknown rule name - Purpose: Refuse misspellings
    if let Some(name) = named.find(|name| !RULE_NAMES.iter().any(|(rule, _)| rule == name)) {
        // Return the refusal - Purpose: Exit code two
        return Err(fail(format!("unknown rule {name:?}")));
    }
    // Conditional block: an unknown severity - Purpose: Only two exist
    if policy.severity.values().any(|value| value != "error" && value != "warning") {
        // Return the refusal - Purpose: Exit code two
        return Err(fail("severity must be error or warning".into()));
    }
    // Conditional block: check formula syntax - Purpose: Fail before any check runs
    if let Some(formula) = &policy.world_size_formula {
        // Parse with stand in values - Purpose: Syntax only
        formula_evaluate(formula, &|_| Some(1)).map_err(&fail)?;
    }
    // Return the policy - Purpose: Valid
    Ok(policy)
}
