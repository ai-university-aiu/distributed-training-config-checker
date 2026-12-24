//! One reader per input format; each turns content into facts and never runs anything.
// Import strict parsing - Purpose: Duplicate keys refused
use crate::document::{document_parse, document_parse_json};
// Import the error types - Purpose: Report bad inputs
use crate::error_model::{CheckerError, Outcome};
// Import the fact set - Purpose: Readers fill it
use crate::facts::FactSet;
// Import the value tree - Purpose: Parsed documents
use serde_json::{Map, Value};

// Limit any count - Purpose: Keep arithmetic safe
pub const MAXIMUM_NUMBER: u64 = 1_000_000_000;
// List the formats - Purpose: Used by the command line
pub const FORMAT_NAMES: [&str; 5] = ["job_spec", "tf_config", "worker_pool_specs", "torchrun_arguments", "slurm_variables"];

// Define a function called readers_schema_error - Purpose: Build a schema error
fn readers_schema_error(location: &str, what: &str) -> CheckerError {
    // Return the error - Purpose: Exit code two
    CheckerError::Configuration(format!("{location}: {what}"))
}

// Define a function called readers_number with a value - Purpose: Accept a whole number or a string of digits
fn readers_number(value: &Value, location: &str, key: &str) -> Outcome<u64> {
    // Read either form - Purpose: Cloud files write large integers as text
    let number = value.as_u64().or_else(|| value.as_str().and_then(|text| text.parse().ok()));
    // Return or refuse - Purpose: Never guess
    number.filter(|number| *number <= MAXIMUM_NUMBER).ok_or_else(|| readers_schema_error(location, &format!("{key} must be a whole number from 0 to {MAXIMUM_NUMBER}")))
}

// Define a function called readers_object with a value - Purpose: Require a mapping with only known keys
fn readers_object<'a>(value: &'a Value, location: &str, what: &str, known: &[&str]) -> Outcome<&'a Map<String, Value>> {
    // Require a mapping - Purpose: Shape check
    let object = value.as_object().ok_or_else(|| readers_schema_error(location, &format!("{what} must be a mapping")))?;
    // Conditional block: refuse unknown keys when a list is given - Purpose: A misspelled key must not pass silently
    if let Some(key) = object.keys().find(|key| !known.is_empty() && !known.contains(&key.as_str())) {
        // Return the refusal - Purpose: Exit code two
        return Err(readers_schema_error(location, &format!("unknown key {key:?} in {what}")));
    }
    // Return the mapping - Purpose: Valid
    Ok(object)
}

// Define a function called readers_text with a value - Purpose: Require a short text
fn readers_text<'a>(value: &'a Value, location: &str, key: &str) -> Outcome<&'a str> {
    // Return or refuse - Purpose: Shape check
    value.as_str().filter(|text| !text.is_empty() && text.len() <= 256).ok_or_else(|| readers_schema_error(location, &format!("{key} must be a text of 1 to 256 bytes")))
}

// Define a function called readers_addresses - Purpose: Record the address list of one role
fn readers_addresses(facts: &mut FactSet, role: &str, value: &Value, location: &str) -> Outcome<()> {
    // Require a list - Purpose: Shape check
    let list = value.as_array().ok_or_else(|| readers_schema_error(location, "addresses must be a list"))?;
    // Record the count - Purpose: Compared with replicas
    facts.facts_add_number(&format!("role_addresses:{role}"), list.len() as u64, location);
    // Loop block: record each address - Purpose: Compare and find repeats
    for item in list {
        // Record one address - Purpose: Keep order
        facts.facts_add_text(&format!("address:{role}"), readers_text(item, location, "address")?, location);
    }
    // Return success - Purpose: Done
    Ok(())
}

// Define a function called readers_task - Purpose: Record the task type and index
fn readers_task(facts: &mut FactSet, value: &Value, location: &str) -> Outcome<()> {
    // Require a mapping - Purpose: TensorFlow allows extra keys
    let task = readers_object(value, location, "task", &[])?;
    // Conditional block: record the type - Purpose: Checked against the allowed list
    if let Some(kind) = task.get("type") {
        // Record the type - Purpose: Source kept
        facts.facts_add_text("task_type", readers_text(kind, location, "task type")?, location);
    }
    // Conditional block: record the index - Purpose: Checked against the address list
    if let Some(index) = task.get("index") {
        // Record the index - Purpose: Source kept
        facts.facts_add_number("task_index", readers_number(index, location, "task index")?, location);
    }
    // Return success - Purpose: Done
    Ok(())
}

// Define a function called readers_tf_config - Purpose: Read a TF_CONFIG document
fn readers_tf_config(facts: &mut FactSet, document: &Value, location: &str) -> Outcome<()> {
    // Require a mapping - Purpose: Extra keys are allowed by TensorFlow
    let top = readers_object(document, location, "TF_CONFIG", &[])?;
    // Conditional block: read the cluster - Purpose: Roles and addresses
    if let Some(cluster) = top.get("cluster") {
        // Mark a complete role list - Purpose: A missing role means zero
        facts.facts_add_text("role_set", "cluster", location);
        // Loop block: each role - Purpose: Record its addresses
        for (role, addresses) in readers_object(cluster, location, "cluster", &[])? {
            // Record them - Purpose: Count and values
            readers_addresses(facts, role, addresses, location)?;
        }
    }
    // Conditional block: read the task - Purpose: This machine's role
    if let Some(task) = top.get("task") {
        // Record it - Purpose: Type and index
        readers_task(facts, task, location)?;
    }
    // Return success - Purpose: Done
    Ok(())
}

// Define a function called readers_either - Purpose: Accept both spellings of a cloud key
fn readers_either<'a>(object: &'a Map<String, Value>, camel: &str, snake: &str) -> Option<&'a Value> {
    // Return whichever exists - Purpose: REST and Python spellings
    object.get(camel).or_else(|| object.get(snake))
}

// Define a function called readers_worker_pool_specs - Purpose: Read a Vertex AI custom job
fn readers_worker_pool_specs(facts: &mut FactSet, document: &Value, location: &str) -> Outcome<()> {
    // Require a mapping - Purpose: Vendor keys are ignored
    let top = readers_object(document, location, "job", &[])?;
    // Step into the job spec - Purpose: Both layouts
    let inner = readers_either(top, "jobSpec", "job_spec").and_then(Value::as_object).unwrap_or(top);
    // Require the pools - Purpose: Positions carry meaning
    let pools = readers_either(inner, "workerPoolSpecs", "worker_pool_specs").and_then(Value::as_array).filter(|pools| !pools.is_empty() && pools.len() <= 4).ok_or_else(|| readers_schema_error(location, "workerPoolSpecs must be a list of 1 to 4 pools"))?;
    // Mark a complete role list - Purpose: A missing role means zero
    facts.facts_add_text("role_set", "pools", location);
    // Loop block: each pool in position order - Purpose: Position gives the role
    for (position, (pool, role)) in pools.iter().zip(["chief", "worker", "ps", "evaluator"]).enumerate() {
        // Require a mapping - Purpose: Shape check
        let pool = readers_object(pool, location, "worker pool", &[])?;
        // Match the replica count - Purpose: An empty pool has none
        let count = match readers_either(pool, "replicaCount", "replica_count") {
            // Read it - Purpose: Stated value
            Some(value) => readers_number(value, location, "replicaCount")?,
            // Treat as empty - Purpose: The service default for an empty pool
            None => 0,
        };
        // Record the count - Purpose: Compared with addresses
        facts.facts_add_number(&format!("role_replicas:{role}"), count, location);
        // Conditional block: the first pool - Purpose: It must have exactly one replica
        if position == 0 {
            // Record it - Purpose: Own rule
            facts.facts_add_number("primary_pool_replicas", count, location);
        }
        // Find the machine - Purpose: May be absent
        let machine = readers_either(pool, "machineSpec", "machine_spec").and_then(Value::as_object);
        // Find the GPU count - Purpose: Never guessed from the machine type
        let accelerators = machine.and_then(|machine| readers_either(machine, "acceleratorCount", "accelerator_count"));
        // Conditional block: compute pools only - Purpose: Servers and evaluators may differ
        if let Some(value) = accelerators.filter(|_| position < 2 && count > 0) {
            // Record it - Purpose: Compared across pools
            facts.facts_add_number("accelerators_per_node", readers_number(value, location, "acceleratorCount")?, location);
        }
    }
    // Return success - Purpose: Done
    Ok(())
}

// Define a function called readers_job_spec - Purpose: Read the tool's own strict format
fn readers_job_spec(facts: &mut FactSet, document: &Value, location: &str) -> Outcome<()> {
    // Refuse unknown keys - Purpose: Strict
    let top = readers_object(document, location, "job spec", &["framework", "strategy", "launcher", "roles", "machine", "world_size", "batch", "task"])?;
    // Loop block: the three names - Purpose: Record framework, strategy and launcher
    for key in ["framework", "strategy", "launcher"] {
        // Conditional block: present - Purpose: Record it
        if let Some(value) = top.get(key) {
            // Record the name - Purpose: Source kept
            facts.facts_add_text(key, readers_text(value, location, key)?, location);
        }
    }
    // Conditional block: the roles - Purpose: Replica counts and addresses
    if let Some(roles) = top.get("roles") {
        // Mark a complete role list - Purpose: A missing role means zero
        facts.facts_add_text("role_set", "roles", location);
        // Remember role names - Purpose: Refuse repeats
        let mut seen = Vec::new();
        // Loop block: each role - Purpose: Record its facts
        for role in roles.as_array().ok_or_else(|| readers_schema_error(location, "roles must be a list"))? {
            // Refuse unknown keys - Purpose: Strict
            let role = readers_object(role, location, "role", &["name", "replica_count", "addresses"])?;
            // Require the name - Purpose: Identifies the role
            let name = readers_text(role.get("name").unwrap_or(&Value::Null), location, "role name")?;
            // Conditional block: a role listed twice - Purpose: Refuse ambiguity
            if seen.contains(&name) {
                // Return the refusal - Purpose: Exit code two
                return Err(readers_schema_error(location, &format!("the role {name} is listed twice")));
            }
            // Remember it - Purpose: Detect repeats
            seen.push(name);
            // Conditional block: replica count - Purpose: Compared with addresses
            if let Some(value) = role.get("replica_count") {
                // Record it - Purpose: Source kept
                facts.facts_add_number(&format!("role_replicas:{name}"), readers_number(value, location, "replica_count")?, location);
            }
            // Conditional block: addresses - Purpose: Compared with TF_CONFIG
            if let Some(value) = role.get("addresses") {
                // Record them - Purpose: Count and values
                readers_addresses(facts, name, value, location)?;
            }
        }
    }
    // Loop block: the two number sections - Purpose: Machine and batch values
    for (section, keys) in [("machine", [("node_count", "node_count"), ("processes_per_node", "processes_per_node"), ("accelerators_per_node", "accelerators_per_node")]), ("batch", [("global_size", "global_batch_size"), ("per_replica_size", "per_replica_batch_size"), ("replica_count", "replica_count")])] {
        // Conditional block: present - Purpose: Read its members
        if let Some(value) = top.get(section) {
            // Refuse unknown keys - Purpose: Strict
            let object = readers_object(value, location, section, &keys.map(|(key, _)| key))?;
            // Loop block: each member - Purpose: Record the number
            for (key, name) in keys {
                // Conditional block: present - Purpose: Record it
                if let Some(value) = object.get(key) {
                    // Record it - Purpose: Source kept
                    facts.facts_add_number(name, readers_number(value, location, key)?, location);
                }
            }
        }
    }
    // Conditional block: the world size - Purpose: Checked against the product
    if let Some(value) = top.get("world_size") {
        // Record it - Purpose: Source kept
        facts.facts_add_number("world_size", readers_number(value, location, "world_size")?, location);
    }
    // Conditional block: the task - Purpose: This machine's role
    if let Some(task) = top.get("task") {
        // Record it - Purpose: Type and index
        readers_task(facts, task, location)?;
    }
    // Return success - Purpose: Done
    Ok(())
}

// Define a function called readers_shell_lines - Purpose: Join continued lines and split them into words without running anything
fn readers_shell_lines(text: &str) -> Vec<Vec<String>> {
    // Join continuations - Purpose: One command per line
    let joined = text.replace("\\\r\n", " ").replace("\\\n", " ");
    // Return the words of each line - Purpose: Stop at comments and drop quote marks
    joined.lines().map(|line| line.split_whitespace().take_while(|word| !word.starts_with('#')).map(|word| word.replace(['"', '\''], "")).collect()).collect()
}

// Define a function called readers_torchrun_start - Purpose: Find where torchrun arguments begin on a line
fn readers_torchrun_start(words: &[String]) -> Option<usize> {
    // Conditional block: printed or mapping lines are not commands - Purpose: Avoid false matches
    if words.first().is_some_and(|word| word == "echo" || word.ends_with(':')) {
        // Return nothing - Purpose: Not a command
        return None;
    }
    // Return the next position - Purpose: Arguments follow
    words.iter().position(|word| word == "torchrun" || word.ends_with("/torchrun") || word == "torch.distributed.run").map(|position| position + 1).filter(|start| *start < words.len())
}

// Define a function called readers_torchrun_words - Purpose: Read the launcher flags that come before the script
fn readers_torchrun_words(facts: &mut FactSet, words: &[String], location: &str) -> Outcome<()> {
    // Record the launcher - Purpose: Shapes other rules
    facts.facts_add_text("launcher", "torchrun", location);
    // Mark a real command - Purpose: Slurm tasks become launchers
    facts.facts_add_text("torchrun", "present", location);
    // Track stated flags - Purpose: Defaults apply otherwise
    let (mut nodes_stated, mut processes_stated) = (false, false);
    // Start at the first argument - Purpose: Walk in order
    let mut index = 0;
    // Loop block: walk the flags - Purpose: Stop at the training script
    while index < words.len() && words[index].starts_with('-') {
        // Split flag and value - Purpose: Accept the equals form
        let (flag, attached) = match words[index].split_once('=') {
            // Use the attached value - Purpose: Equals form
            Some((flag, value)) => (flag.to_string(), Some(value.to_string())),
            // No attached value - Purpose: Space form
            None => (words[index].clone(), None),
        };
        // Normalize the spelling - Purpose: Underscores and dashes are both accepted
        let flag = flag.trim_start_matches('-').replace('_', "-");
        // Move past the flag - Purpose: Value may follow
        index += 1;
        // Conditional block: flags without a value - Purpose: Do not swallow the script name
        if ["standalone", "no-python", "module", "m", "run-path"].contains(&flag.as_str()) {
            // Conditional block: module flags end the launcher flags - Purpose: The next word is the script
            if flag == "m" || flag == "module" {
                // Stop reading - Purpose: Script follows
                break;
            }
            // Conditional block: standalone means one node - Purpose: It is a stated value
            if flag == "standalone" && !nodes_stated {
                // Record one node - Purpose: Documented meaning
                facts.facts_add_number("node_count", 1, location);
                // Mark as stated - Purpose: No second default
                nodes_stated = true;
            }
            // Read the next flag - Purpose: No value
            continue;
        }
        // Match the value - Purpose: Take the attached one or the next word
        let value = match attached {
            // Use it - Purpose: Equals form
            Some(value) => value,
            // No equals sign - Purpose: The value is the next word
            None => {
                // Consume the next word - Purpose: Space form
                index += 1;
                // Return the word - Purpose: Empty when missing
                words.get(index - 1).cloned().unwrap_or_default()
            }
        };
        // Match the flags that matter - Purpose: Others are ignored
        let name = match flag.as_str() {
            // Node count flag - Purpose: Stated
            "nnodes" => { nodes_stated = true; "node_count" }
            // Process count flag - Purpose: Stated
            "nproc-per-node" => { processes_stated = true; "processes_per_node" }
            // Rank flag - Purpose: Checked for range
            "node-rank" => "node_rank",
            // Ignore other flags - Purpose: Not compared
            _ => continue,
        };
        // Conditional block: record only literal numbers - Purpose: Variables, ranges and the word gpu stay unknown
        if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
            // Record it - Purpose: Source kept
            facts.facts_add_number(name, readers_number(&Value::String(value), location, name)?, location);
        }
    }
    // Loop block: apply documented defaults - Purpose: torchrun starts one node and one process unless told otherwise
    for (stated, name) in [(nodes_stated, "node_count"), (processes_stated, "processes_per_node")] {
        // Conditional block: flag absent - Purpose: Record the default and say so
        if !stated {
            // Record one - Purpose: Named as a default
            facts.facts_add_number(name, 1, &format!("{location} (torchrun default)"));
        }
    }
    // Return success - Purpose: Done
    Ok(())
}

// Define a function called readers_torchrun - Purpose: Read a command line or a JSON argument list
fn readers_torchrun(facts: &mut FactSet, text: &str, location: &str) -> Outcome<()> {
    // Conditional block: a JSON list - Purpose: Container arguments are often written this way
    let lines: Vec<Vec<String>> = if text.trim_start().starts_with('[') {
        // Parse strictly - Purpose: Same limits
        let document = document_parse_json(text, location)?;
        // Require texts - Purpose: Shape check
        let words = document.as_array().and_then(|items| items.iter().map(|item| item.as_str().map(String::from)).collect::<Option<Vec<_>>>());
        // One command - Purpose: The whole list
        vec![words.ok_or_else(|| readers_schema_error(location, "the argument list must hold only texts"))?]
    } else {
        // Split the text - Purpose: Command lines
        readers_shell_lines(text)
    };
    // Find the commands - Purpose: May be several
    let commands: Vec<&[String]> = lines.iter().filter_map(|words| readers_torchrun_start(words).map(|start| &words[start..])).collect();
    // Conditional block: a bare argument list - Purpose: The word torchrun may be left out
    if commands.is_empty() {
        // Join everything - Purpose: One argument list
        let words: Vec<String> = lines.concat();
        // Conditional block: it must look like arguments - Purpose: Refuse unrelated text
        if !words.first().is_some_and(|word| word.starts_with('-')) {
            // Return the refusal - Purpose: Exit code two
            return Err(readers_schema_error(location, "no torchrun command or argument list was found"));
        }
        // Read them - Purpose: Done
        return readers_torchrun_words(facts, &words, location);
    }
    // Loop block: each command - Purpose: Every one is compared
    for words in commands {
        // Read it - Purpose: Same source
        readers_torchrun_words(facts, words, location)?;
    }
    // Return success - Purpose: Done
    Ok(())
}

// Define a function called readers_slurm - Purpose: Read Slurm directives, variables and any torchrun command
fn readers_slurm(facts: &mut FactSet, text: &str, location: &str) -> Outcome<()> {
    // Mark a Slurm input - Purpose: Shapes the launcher rule
    facts.facts_add_text("slurm", "present", location);
    // Loop block: each raw line - Purpose: Directives live in comments and variables in assignments
    for line in text.lines() {
        // Drop surrounding space - Purpose: Simple matching
        let line = line.trim();
        // Collect option and value pairs - Purpose: One handling for both forms
        let mut pairs: Vec<(String, String)> = Vec::new();
        // Conditional block: a directive line - Purpose: Split its options
        if let Some(rest) = line.strip_prefix("#SBATCH") {
            // Split the words - Purpose: Stop at comments
            let words: Vec<&str> = rest.split_whitespace().take_while(|word| !word.starts_with('#')).collect();
            // Loop block: each word - Purpose: Pair options with values
            for (position, word) in words.iter().enumerate() {
                // Conditional block: options only - Purpose: Values are taken with their option
                if word.starts_with('-') {
                    // Conditional block: a short option with its number attached - Purpose: Slurm accepts -N2 and -n8
                    if let Some((option, value)) = word.split_at_checked(2).filter(|(option, value)| (*option == "-N" || *option == "-n") && !value.is_empty()) {
                        // Keep the pair - Purpose: Handled below
                        pairs.push((option.to_string(), value.to_string()));
                        // Read the next word - Purpose: This one is done
                        continue;
                    }
                    // Accept both forms - Purpose: Equals or space
                    let (option, value) = word.split_once('=').unwrap_or((word, words.get(position + 1).copied().unwrap_or("")));
                    // Keep the pair - Purpose: Handled below
                    pairs.push((option.to_string(), value.to_string()));
                }
            }
        // Else an assignment line - Purpose: Read a variable
        } else if let Some((name, value)) = line.strip_prefix("export ").unwrap_or(line).split_once('=') {
            // Keep the assignment - Purpose: Variable form
            pairs.push((name.to_string(), value.trim_matches(['"', '\'']).to_string()));
        }
        // Loop block: each pair - Purpose: Record the values that matter
        for (option, value) in pairs {
            // Match the option - Purpose: Map to a fact name
            let name = match option.as_str() {
                // Node count - Purpose: Three spellings
                "-N" | "--nodes" | "SLURM_NNODES" | "SLURM_JOB_NUM_NODES" => "node_count",
                // Tasks per node - Purpose: Meaning depends on torchrun
                "--ntasks-per-node" | "SLURM_NTASKS_PER_NODE" => "slurm_tasks_per_node",
                // Total tasks - Purpose: Meaning depends on torchrun
                "-n" | "--ntasks" | "SLURM_NTASKS" => "slurm_tasks",
                // GPUs per node - Purpose: Several spellings
                "--gres" | "--gpus-per-node" | "SLURM_GPUS_PER_NODE" | "SLURM_GPUS_ON_NODE" => "accelerators_per_node",
                // Declared world size - Purpose: Checked against the product
                "WORLD_SIZE" => "world_size",
                // Ignore other options - Purpose: Not compared
                _ => continue,
            };
            // Choose the number text - Purpose: A GPU request may carry a type name
            let digits = match option.as_str() {
                // Read the GPU entry - Purpose: Other resources are ignored
                "--gres" => value.split(',').find(|part| *part == "gpu" || part.starts_with("gpu:")).map(|part| if part == "gpu" { "1" } else { part.rsplit(':').next().unwrap_or("") }),
                // Read after the type - Purpose: Type is optional
                "--gpus-per-node" => value.rsplit(':').next(),
                // Use the value - Purpose: Plain number
                _ => Some(value.as_str()),
            };
            // Conditional block: record only literal numbers - Purpose: Ranges and variables stay unknown
            if let Some(digits) = digits.filter(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())) {
                // Record it - Purpose: Source kept
                facts.facts_add_number(name, readers_number(&Value::from(digits), location, &option)?, location);
            }
        }
    }
    // Loop block: torchrun commands inside the script - Purpose: The script may launch torchrun
    for words in readers_shell_lines(text) {
        // Conditional block: a command line - Purpose: Read its flags
        if let Some(start) = readers_torchrun_start(&words) {
            // Read the command - Purpose: A node count given through a Slurm variable is stated, so no default applies
            readers_torchrun_words(facts, &words[start..], location)?;
        }
    }
    // Return success - Purpose: Done
    Ok(())
}

// Define a function called readers_detect_format - Purpose: Name the format from the content alone
pub fn readers_detect_format(text: &str, location: &str) -> Outcome<&'static str> {
    // Conditional block: Slurm markers - Purpose: Directives or variables at the start of a line
    if text.lines().any(|line| ["#SBATCH", "SLURM_", "export SLURM_"].iter().any(|mark| line.trim_start().starts_with(mark))) {
        // Return Slurm - Purpose: Marked content
        return Ok("slurm_variables");
    }
    // Conditional block: a torchrun command line - Purpose: Found by its position, not by the word alone
    if !text.trim_start().starts_with(['{', '[']) && readers_shell_lines(text).iter().any(|words| readers_torchrun_start(words).is_some()) {
        // Return torchrun - Purpose: Command text
        return Ok("torchrun_arguments");
    }
    // Parse the structured forms - Purpose: Strict
    let document = document_parse(text, location)?;
    // Conditional block: a list of texts - Purpose: Container arguments
    if document.is_array() {
        // Return torchrun - Purpose: Argument list
        return Ok("torchrun_arguments");
    }
    // Test for a top key - Purpose: Classification
    let has = |key: &str| document.get(key).is_some();
    // Match the top keys - Purpose: Each format has its own
    Ok(if has("cluster") || (has("task") && has("environment")) { "tf_config" } else if ["workerPoolSpecs", "worker_pool_specs", "jobSpec", "job_spec"].iter().any(|key| has(key)) { "worker_pool_specs" } else { "job_spec" })
}

// Define a function called readers_read - Purpose: Read one input into facts
pub fn readers_read(facts: &mut FactSet, format: &str, text: &str, location: &str) -> Outcome<()> {
    // Match the format - Purpose: One reader each
    match format {
        // Read torchrun - Purpose: Command or list
        "torchrun_arguments" => readers_torchrun(facts, text, location),
        // Read Slurm - Purpose: Script or variables
        "slurm_variables" => readers_slurm(facts, text, location),
        // Read TF_CONFIG - Purpose: Structured
        "tf_config" => readers_tf_config(facts, &document_parse(text, location)?, location),
        // Read pools - Purpose: Structured
        "worker_pool_specs" => readers_worker_pool_specs(facts, &document_parse(text, location)?, location),
        // Read the job spec - Purpose: Structured
        _ => readers_job_spec(facts, &document_parse(text, location)?, location),
    }
}
