//! Commands, options and exit codes.
// Import the code scanner - Purpose: For the code option
use crate::code_reader::code_reader_scan;
// Import the error types - Purpose: Exit codes
use crate::error_model::{CheckerError, Outcome};
// Import the fact set - Purpose: Filled by readers
use crate::facts::FactSet;
// Import the policy - Purpose: Team settings
use crate::policy::{policy_parse, Policy};
// Import the readers - Purpose: One per format
use crate::readers::{readers_detect_format, readers_read, FORMAT_NAMES};
// Import the report - Purpose: Output
use crate::report::{report_render_explanation, report_render_json, report_render_text, InputRecord, Report};
// Import the rules - Purpose: The checks
use crate::rules::{rules_all, rules_evaluate};
// Import the storage door - Purpose: All files pass through it
use crate::storage_adapter::StorageAdapter;
// Import the argument parser - Purpose: Commands and help
use clap::{Args, Parser, Subcommand};

// Limit each input - Purpose: Four mebibytes
pub const MAXIMUM_BYTES: usize = 4 * 1024 * 1024;
// Limit the number of inputs - Purpose: Bound the work
pub const MAXIMUM_INPUTS: usize = 64;

// Define the structure called Execution - Purpose: What a run produced
pub struct Execution {
    // Field for the exit code - Purpose: The contract
    pub exit_code: i32,
    // Field for normal output - Purpose: Report
    pub output: String,
    // Field for error output - Purpose: Problems
    pub error: String,
}

// Derive argument parsing - Purpose: From this structure
#[derive(Parser)]
// Describe the program - Purpose: Shown in help
#[command(name = "distributed_training_config_checker", version, about = "Reports where the files of a distributed training job disagree")]
// Define the structure called CommandLine - Purpose: The top level
struct CommandLine {
    // Read a command - Purpose: One of three
    #[command(subcommand)]
    // Field for the command - Purpose: Chosen action
    command: Command,
}

// Derive subcommands - Purpose: From this list
#[derive(Subcommand)]
// Use whole word names - Purpose: Organization style
#[command(rename_all = "snake_case")]
// Define the commands - Purpose: Check, explain and list
enum Command {
    /// Evaluate every rule
    // The gate - Purpose: Main command
    Check(CheckArguments),
    /// Show one rule with every fact and its source
    // The explain command - Purpose: Show the evidence behind one rule
    Explain {
        // Same options as check - Purpose: One definition
        #[command(flatten)]
        // Field for the options - Purpose: Inputs
        arguments: CheckArguments,
        /// The rule name, as printed by list_rules
        // A named option - Purpose: Required
        #[arg(long)]
        // Field for the rule - Purpose: Which one
        rule: String,
    },
    /// Print every rule name and meaning
    // The catalogue - Purpose: No options
    ListRules,
}

// Derive options - Purpose: Shared by two commands
#[derive(Args)]
// Use whole word names - Purpose: Organization style
#[command(rename_all = "snake_case")]
// Define the structure called CheckArguments - Purpose: Options of check and explain
struct CheckArguments {
    /// A settings file; may be repeated
    // At least one - Purpose: Something to check
    #[arg(long, required = true)]
    // Field for inputs - Purpose: Compared together
    input: Vec<String>,
    /// A Python training file, read as text; may be repeated
    // Optional - Purpose: Enables code rules
    #[arg(long)]
    // Field for code - Purpose: Never executed
    code: Vec<String>,
    /// Force one format for every input
    // Only known formats - Purpose: Refuse others
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(FORMAT_NAMES))]
    // Field for the format - Purpose: Detected when absent
    format: Option<String>,
    /// Name the launcher, replacing what the inputs say
    // Known launchers - Purpose: Refuse others
    #[arg(long, value_parser = ["torchrun", "slurm", "tensorflow", "vertex"])]
    // Field for the launcher - Purpose: Shapes two rules
    launcher: Option<String>,
    /// A policy file
    // Optional - Purpose: Team settings
    #[arg(long)]
    // Field for the policy - Purpose: Location
    policy: Option<String>,
    /// The report form
    // Two forms - Purpose: JSON by default
    #[arg(long, default_value = "json", value_parser = ["json", "text"])]
    // Field for the form - Purpose: Chosen output
    output_format: String,
    /// Write the report to this location instead of printing it
    // Optional - Purpose: Local or cloud
    #[arg(long)]
    // Field for the destination - Purpose: Location
    output_file: Option<String>,
}

// Define a function called command_line_read_text - Purpose: Read one location as text within the limit
fn command_line_read_text(storage: &dyn StorageAdapter, location: &str) -> Outcome<String> {
    // Read the bytes - Purpose: Limit enforced by the adapter
    let bytes = storage.storage_adapter_read(location, MAXIMUM_BYTES)?;
    // Conditional block: an adapter must not exceed the limit - Purpose: Check again in the core
    if bytes.len() > MAXIMUM_BYTES {
        // Return the refusal - Purpose: Exit code three
        return Err(CheckerError::Unreadable(format!("{location} is larger than {MAXIMUM_BYTES} bytes")));
    }
    // Require text - Purpose: Binary files are refused
    let text = String::from_utf8(bytes).map_err(|_| CheckerError::Unreadable(format!("{location} is not UTF-8 text")))?;
    // Return without a byte order mark - Purpose: Some editors add one
    Ok(text.strip_prefix('\u{feff}').map(String::from).unwrap_or(text))
}

// Define a function called command_line_report - Purpose: Read everything and evaluate the rules
fn command_line_report(storage: &dyn StorageAdapter, arguments: &CheckArguments) -> Outcome<Report> {
    // Conditional block: too many inputs - Purpose: Refuse before reading anything
    if arguments.input.len() + arguments.code.len() > MAXIMUM_INPUTS {
        // Return the refusal - Purpose: Exit code two
        return Err(CheckerError::Configuration(format!("more than {MAXIMUM_INPUTS} inputs were given")));
    }
    // Match the policy option - Purpose: Read it first so a bad policy stops early
    let policy = match &arguments.policy {
        // Read and validate - Purpose: Strict
        Some(location) => policy_parse(&command_line_read_text(storage, location)?, location)?,
        // Use defaults - Purpose: No file
        None => Policy::default(),
    };
    // Start with no facts - Purpose: Readers add them
    let mut facts = FactSet::default();
    // Record what was read - Purpose: Report
    let mut inputs = Vec::new();
    // Loop block: each input - Purpose: Detect and read
    for location in &arguments.input {
        // Read it - Purpose: Limited
        let text = command_line_read_text(storage, location)?;
        // Conditional block: an empty file - Purpose: It cannot describe a job
        if text.trim().is_empty() {
            // Return the refusal - Purpose: Exit code three
            return Err(CheckerError::Unreadable(format!("{location} is empty")));
        }
        // Match the format - Purpose: Forced or detected
        let format = match &arguments.format {
            // Use the forced format - Purpose: User choice
            Some(format) => format.clone(),
            // Detect it - Purpose: From content
            None => readers_detect_format(&text, location)?.to_string(),
        };
        // Read the facts - Purpose: One reader
        readers_read(&mut facts, &format, &text, location)?;
        // Record it - Purpose: Report
        inputs.push(InputRecord { location: location.clone(), format });
    }
    // Loop block: each code file - Purpose: Scan as text
    for location in &arguments.code {
        // Scan it - Purpose: Never run
        code_reader_scan(&mut facts, &command_line_read_text(storage, location)?, location)?;
        // Record it - Purpose: Report
        inputs.push(InputRecord { location: location.clone(), format: "python_code".into() });
    }
    // Conditional block: the launcher option - Purpose: The user's word replaces the files
    if let Some(launcher) = &arguments.launcher {
        // Drop file values - Purpose: Replaced
        facts.facts.retain(|fact| fact.name != "launcher");
        // Add the option - Purpose: Named source
        facts.facts_add_text("launcher", launcher, "command line");
    }
    // Conditional block: Slurm without torchrun - Purpose: Slurm tasks are then the training processes
    if facts.facts_texts("torchrun").is_empty() && arguments.launcher.as_deref() != Some("torchrun") {
        // Loop block: rename the facts - Purpose: Compare them with the other settings
        for fact in &mut facts.facts {
            // Match the name - Purpose: Two names change meaning
            match fact.name.as_str() {
                // Tasks per node - Purpose: Processes per node
                "slurm_tasks_per_node" => fact.name = "processes_per_node".into(),
                // Total tasks - Purpose: World size
                "slurm_tasks" => fact.name = "world_size".into(),
                // Keep others - Purpose: Unchanged
                _ => {}
            }
        }
    }
    // Derive node counts from role lists - Purpose: Compare them with launchers
    cluster_node_counts(&mut facts);
    // Evaluate - Purpose: Pure step
    let results = rules_evaluate(&facts, &policy);
    // Decide the verdict - Purpose: Warnings do not fail
    let failed = results.iter().any(|result| result.status == "failed" && result.severity == "error");
    // Return the report - Purpose: Done
    Ok(Report { tool: "distributed_training_config_checker", version: env!("CARGO_PKG_VERSION"), status: if failed { "failed" } else { "passed" }, inputs, facts: facts.facts, results })
}

// Define a function called cluster_node_counts - Purpose: A role list without parameter servers states a node count
fn cluster_node_counts(facts: &mut FactSet) {
    // Sources with role lists - Purpose: Each judged alone
    let sources: Vec<String> = facts.facts_texts("role_set").iter().map(|(_, source)| source.to_string()).collect();
    // Loop block: each source - Purpose: Sum its compute roles
    for source in sources {
        // Define a function called total with role names - Purpose: Add up the replicas of those roles in this source
        let total = |roles: &[&str]| {
            // Sum the roles - Purpose: Prefer replica counts and fall back to addresses
            roles.iter().map(|role| ["role_replicas", "role_addresses"].iter().find_map(|kind| facts.facts_numbers(&format!("{kind}:{role}")).into_iter().find(|(_, from)| *from == source).map(|(count, _)| count)).unwrap_or(0)).fold(0u64, u64::saturating_add)
        };
        // Count both kinds - Purpose: Servers change the meaning
        let (compute, servers) = (total(&["chief", "master", "worker"]), total(&["ps"]));
        // Conditional block: a plain compute cluster - Purpose: Each compute replica is one node
        if compute > 0 && servers == 0 {
            // Record it - Purpose: Compared with other sources
            facts.facts_add_number("node_count", compute, &source);
        }
    }
}

// Define a function called command_line_finish - Purpose: Print or write the text of a report
fn command_line_finish(storage: &dyn StorageAdapter, text: String, output_file: &Option<String>, exit_code: i32) -> Outcome<Execution> {
    // Match the destination - Purpose: File or standard output
    match output_file {
        // A named destination - Purpose: Send the report there
        Some(location) => {
            // Write it - Purpose: Through the adapter
            storage.storage_adapter_write(location, text.as_bytes())?;
            // Return silence - Purpose: The file has it
            Ok(Execution { exit_code, output: String::new(), error: String::new() })
        }
        // Return the text - Purpose: Printed by the program
        None => Ok(Execution { exit_code, output: text, error: String::new() }),
    }
}

// Define a function called command_line_dispatch - Purpose: Carry out one parsed command
fn command_line_dispatch(storage: &dyn StorageAdapter, command: Command) -> Outcome<Execution> {
    // Match the command - Purpose: One block each
    match command {
        // The check arm - Purpose: Run the gate
        Command::Check(arguments) => {
            // Build the report - Purpose: All rules
            let report = command_line_report(storage, &arguments)?;
            // One on a finding - Purpose: Contract
            let exit_code = i32::from(report.status == "failed");
            // Render it - Purpose: Chosen form
            let text = if arguments.output_format == "text" { report_render_text(&report) } else { report_render_json(&report) };
            // Deliver it - Purpose: Done
            command_line_finish(storage, text, &arguments.output_file, exit_code)
        }
        // The explain arm - Purpose: Show one rule
        Command::Explain { arguments, rule } => {
            // Require a known rule - Purpose: Before reading
            let (name, meaning) = rules_all().find(|(name, _)| *name == rule).ok_or_else(|| CheckerError::Configuration(format!("unknown rule {rule:?}; run list_rules")))?;
            // Build the report - Purpose: Same as check
            let report = command_line_report(storage, &arguments)?;
            // Judge this rule only - Purpose: Contract
            let exit_code = i32::from(report.results.iter().any(|result| result.rule == name && result.status == "failed" && result.severity == "error"));
            // Deliver it - Purpose: Done
            command_line_finish(storage, report_render_explanation(&report, name, meaning), &arguments.output_file, exit_code)
        }
        // Return the catalogue - Purpose: No files
        Command::ListRules => Ok(Execution { exit_code: 0, output: rules_all().map(|(name, meaning)| format!("{name} - {meaning}\n")).collect(), error: String::new() }),
    }
}

// Define a function called command_line_run - Purpose: The single entry point of the tool
pub fn command_line_run(storage: &dyn StorageAdapter, arguments: &[String]) -> Execution {
    // Match the parse - Purpose: Help goes to output and mistakes to error
    let parsed = match CommandLine::try_parse_from(std::iter::once("distributed_training_config_checker".to_string()).chain(arguments.iter().cloned())) {
        // Use it - Purpose: Valid
        Ok(parsed) => parsed,
        // Return a usage error - Purpose: Exit code two
        Err(problem) if problem.use_stderr() => return Execution { exit_code: 2, output: String::new(), error: problem.to_string() },
        // Return help or version - Purpose: Success
        Err(help) => return Execution { exit_code: 0, output: help.to_string(), error: String::new() },
    };
    // Return the outcome - Purpose: Map errors to codes
    command_line_dispatch(storage, parsed.command).unwrap_or_else(|problem| Execution { exit_code: problem.error_model_exit_code(), output: String::new(), error: format!("error: {}\n", problem.error_model_message()) })
}
