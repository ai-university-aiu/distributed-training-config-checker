//! The checks: pure functions of the facts and the policy.
// Import the facts - Purpose: Rule input
use crate::facts::{FactSet, FactValue};
// Import the evaluator - Purpose: Team formula
use crate::formula::formula_evaluate;
// Import the policy - Purpose: Team settings
use crate::policy::Policy;
// Import serialization - Purpose: Results appear in the report
use serde::Serialize;
// Import ordered collections - Purpose: Deterministic messages
use std::collections::{BTreeMap, BTreeSet};

// List every rule with its meaning - Purpose: Order of the report
pub const RULE_NAMES: [(&str, &str); 20] = [
    // Rule entry - Purpose: Name and meaning
    ("task_type_allowed", "the task type is chief, worker, ps, evaluator, master or one the policy adds"),
    // Rule entry - Purpose: Name and meaning
    ("task_type_in_cluster", "the task type has addresses in its cluster, except evaluator"),
    // Rule entry - Purpose: Name and meaning
    ("task_index_in_range", "the task index or node rank lies inside its list"),
    // Rule entry - Purpose: Name and meaning
    ("single_chief", "there is at most one chief or master"),
    // Rule entry - Purpose: Name and meaning
    ("no_master_role", "the deprecated master entry is not used"),
    // Rule entry - Purpose: Name and meaning
    ("unique_addresses", "no address appears twice in one cluster"),
    // Rule entry - Purpose: Name and meaning
    ("cluster_addresses_agree", "every source lists the same addresses for a role"),
    // Rule entry - Purpose: Name and meaning
    ("role_counts_agree", "address counts and replica counts of each role are equal"),
    // Rule entry - Purpose: Name and meaning
    ("primary_pool_single_replica", "the first worker pool has exactly one replica"),
    // Rule entry - Purpose: Name and meaning
    ("node_count_agrees", "every source states the same number of nodes"),
    // Rule entry - Purpose: Name and meaning
    ("processes_per_node_agrees", "every source states the same processes per node"),
    // Rule entry - Purpose: Name and meaning
    ("accelerators_agree", "every source states the same accelerators per node"),
    // Rule entry - Purpose: Name and meaning
    ("world_size_matches", "the declared world size equals nodes times processes per node or the policy formula"),
    // Rule entry - Purpose: Name and meaning
    ("processes_within_accelerators", "processes per node do not exceed accelerators per node"),
    // Rule entry - Purpose: Name and meaning
    ("no_idle_accelerators", "a one process per accelerator launcher leaves no accelerator idle"),
    // Rule entry - Purpose: Name and meaning
    ("one_launcher_per_node", "Slurm starts one torchrun launcher per node"),
    // Rule entry - Purpose: Name and meaning
    ("global_batch_divisible", "the global batch size divides evenly by the replicas"),
    // Rule entry - Purpose: Name and meaning
    ("batch_sizes_consistent", "global batch size equals per replica batch size times replicas"),
    // Rule entry - Purpose: Name and meaning
    ("strategy_agrees", "the strategy in the code equals the strategy in the job spec"),
    // Rule entry - Purpose: Name and meaning
    ("strategy_fits_cluster", "the strategy suits the shape of the cluster"),
// End of the list - Purpose: Dataset rule follows separately
];
// The code rule - Purpose: Listed last
pub const DATASET_RULE: (&str, &str) = ("dataset_distributed", "a custom training loop under a multiple replica strategy distributes its dataset");

// Define a function called rules_all - Purpose: Give every rule including the code rule
pub fn rules_all() -> impl Iterator<Item = (&'static str, &'static str)> {
    // Join the lists - Purpose: One order everywhere
    RULE_NAMES.into_iter().chain([DATASET_RULE])
}

// Derive the usual traits - Purpose: Printing
#[derive(Clone, Debug, Serialize)]
// Define the structure called RuleResult - Purpose: One line of the report
pub struct RuleResult {
    // Field for the rule - Purpose: Name
    pub rule: String,
    // Field for the status - Purpose: passed, failed, unknown, not_applicable or disabled
    pub status: String,
    // Field for severity - Purpose: error or warning
    pub severity: String,
    // Field for the explanation - Purpose: Names values and sources
    pub message: String,
}

// Define the outcome of a rule - Purpose: Four honest answers
enum Verdict {
    // The facts agree - Purpose: Good
    Passed,
    // The facts disagree - Purpose: With the reason
    Failed(String),
    // A needed fact is missing - Purpose: Never guessed
    Unknown,
    // The rule does not concern this job - Purpose: Not a gap
    NotApplicable,
}

// Define a function called rules_verdict - Purpose: Turn a list of problems into an answer
fn rules_verdict(evaluated: bool, problems: Vec<String>) -> Verdict {
    // Choose the answer - Purpose: Problems first, then whether anything was compared
    if !problems.is_empty() { Verdict::Failed(problems.join("; ")) } else if evaluated { Verdict::Passed } else { Verdict::Unknown }
}

// Define a function called rules_listing - Purpose: Spell values with their sources
fn rules_listing(values: &[(u64, &str)]) -> String {
    // Join them - Purpose: Readable
    values.iter().map(|(value, source)| format!("{value} in {source}")).collect::<Vec<_>>().join(", ")
}

// Define a function called rules_same - Purpose: Require all numbers of one name to be equal
fn rules_same(label: &str, values: &[(u64, &str)]) -> Option<String> {
    // Return a problem when unequal - Purpose: Name every source
    values.iter().any(|(value, _)| *value != values[0].0).then(|| format!("{label} differs: {}", rules_listing(values)))
}

// Define the structure called RoleTable - Purpose: Role counts per source, with master treated as chief
struct RoleTable {
    // Field for counts - Purpose: Source then role
    counts: BTreeMap<String, BTreeMap<String, u64>>,
}

// Define a function called rules_role_table - Purpose: Gather the complete role lists
fn rules_role_table(facts: &FactSet, prefix: &str) -> RoleTable {
    // Create the table - Purpose: Ordered
    let mut counts: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    // Loop block: each fact - Purpose: Keep the role numbers
    for fact in &facts.facts {
        // Conditional block: a number of the wanted kind - Purpose: Add it to its source
        if let (Some(role), FactValue::Number(value)) = (fact.name.strip_prefix(prefix), &fact.value) {
            // Treat master as chief - Purpose: Same position
            let role = if role == "master" { "chief" } else { role };
            // Add the count - Purpose: Per source
            *counts.entry(fact.source.clone()).or_default().entry(role.to_string()).or_default() += value;
        }
    }
    // Return the table - Purpose: Done
    RoleTable { counts }
}

// Define a function called rules_is_tensorflow - Purpose: Decide whether one process drives all accelerators of a node
fn rules_is_tensorflow(facts: &FactSet) -> bool {
    // Return the judgement - Purpose: Any TensorFlow sign
    facts.facts_texts("framework").iter().any(|(value, _)| value.eq_ignore_ascii_case("tensorflow")) || !facts.facts_texts("strategy").is_empty() || !facts.facts_texts("code_strategy").is_empty() || facts.facts_texts("role_set").iter().any(|(value, _)| *value == "cluster")
}

// Define a function called rules_replica_count - Purpose: Number of model copies, when knowable
fn rules_replica_count(facts: &FactSet) -> Option<u64> {
    // Conditional block: an explicit count wins - Purpose: The team stated it
    if !facts.facts_numbers("replica_count").is_empty() {
        // Return it - Purpose: Stated
        return facts.facts_agreed_number("replica_count");
    }
    // Need the node count - Purpose: Both formulas use it
    let nodes = facts.facts_agreed_number("node_count")?;
    // Conditional block: TensorFlow jobs - Purpose: One replica per accelerator
    if rules_is_tensorflow(facts) {
        // Some strategies count differently - Purpose: Do not guess
        let unclear = facts.facts_texts("strategy").iter().chain(facts.facts_texts("code_strategy").iter()).any(|(name, _)| name.contains("TPU") || name.contains("ParameterServer"));
        // Return nodes times accelerators - Purpose: A machine without accelerators holds one replica
        return if unclear { None } else { nodes.checked_mul(facts.facts_agreed_number("accelerators_per_node")?.max(1)) };
    }
    // Return the process count - Purpose: One replica per process
    nodes.checked_mul(facts.facts_agreed_number("processes_per_node")?)
}

// Define a function called rules_cluster_rule - Purpose: The rules about tasks, addresses and roles
fn rules_cluster_rule(name: &str, facts: &FactSet, policy: &Policy) -> Verdict {
    // Collect problems - Purpose: Report all of them
    let mut problems = Vec::new();
    // Address counts - Purpose: Per source
    let addresses = rules_role_table(facts, "role_addresses:");
    // Replica counts - Purpose: Per source
    let replicas = rules_role_table(facts, "role_replicas:");
    // Task types - Purpose: With sources
    let types = facts.facts_texts("task_type");
    // Match the rule - Purpose: One block each
    let evaluated = match name {
        // The allowed task type rule - Purpose: Catch misspelled types
        "task_type_allowed" => {
            // Loop block: each task type - Purpose: Compare with the allowed list
            for (kind, source) in &types {
                // Conditional block: not allowed - Purpose: Report it
                if !["chief", "worker", "ps", "evaluator", "master"].contains(kind) && !policy.additional_task_types.iter().any(|extra| extra == kind) {
                    // Record it - Purpose: Name the source
                    problems.push(format!("task type {kind:?} in {source} is not allowed"));
                }
            }
            // Evaluated when a type exists - Purpose: Otherwise unknown
            !types.is_empty()
        }
        // The membership and range rules - Purpose: Both look at the task of one source
        "task_type_in_cluster" | "task_index_in_range" => {
            // Track comparisons - Purpose: Unknown without any
            let mut compared = false;
            // Loop block: each task type - Purpose: Look in the same file first
            for (kind, source) in &types {
                // Count in the same source - Purpose: The list it indexes
                let own = facts.facts_numbers(&format!("role_addresses:{kind}")).into_iter().find(|(_, from)| from == source).map(|(count, _)| count);
                // A cluster was given - Purpose: Needed to judge
                let has_cluster = facts.facts_texts("role_set").iter().any(|(value, from)| *value == "cluster" && from == source);
                // Conditional block: nothing to compare with - Purpose: Stay unknown
                if own.is_none() && (!has_cluster || *kind == "evaluator") {
                    // Skip - Purpose: Evaluators may sit outside the cluster
                    continue;
                }
                // Conditional block: the membership rule - Purpose: A type needs addresses
                if name == "task_type_in_cluster" {
                    // Compared - Purpose: Membership judged
                    compared = true;
                    // Conditional block: no addresses - Purpose: Report it
                    if own.unwrap_or(0) == 0 {
                        // Record it - Purpose: Name the source
                        problems.push(format!("task type {kind:?} has no addresses in the cluster of {source}"));
                    }
                // Else the range rule with an index - Purpose: Compare the index with the list
                } else if let Some((index, _)) = facts.facts_numbers("task_index").into_iter().find(|(_, from)| from == source) {
                    // Compared - Purpose: Range judged
                    compared = true;
                    // Conditional block: out of range - Purpose: Report it
                    if index >= own.unwrap_or(0) {
                        // Record it - Purpose: Name the source
                        problems.push(format!("task_index {index} is outside the {} addresses of {kind} in {source}", own.unwrap_or(0)));
                    }
                }
            }
            // Conditional block: node ranks - Purpose: A rank must be below the node count
            if name == "task_index_in_range" {
                // Loop block: each rank - Purpose: Compare with the agreed node count
                for (rank, source) in facts.facts_numbers("node_rank") {
                    // Conditional block: node count known - Purpose: Judge it
                    if let Some(nodes) = facts.facts_agreed_number("node_count") {
                        // Compared - Purpose: Range judged
                        compared = true;
                        // Conditional block: out of range - Purpose: Report it
                        if rank >= nodes {
                            // Record it - Purpose: Name the source
                            problems.push(format!("node rank {rank} in {source} is outside {nodes} nodes"));
                        }
                    }
                }
            }
            // Evaluated when something was compared - Purpose: Otherwise unknown
            compared
        }
        // The single chief rule - Purpose: Two chiefs would fight
        "single_chief" => {
            // Loop block: both tables - Purpose: Addresses and replicas
            for (source, roles) in addresses.counts.iter().chain(&replicas.counts) {
                // Count chiefs - Purpose: Master included
                let chiefs = roles.get("chief").copied().unwrap_or(0);
                // Conditional block: more than one - Purpose: Report it
                if chiefs > 1 {
                    // Record it - Purpose: Name the source
                    problems.push(format!("{chiefs} chief or master entries in {source}"));
                }
            }
            // Evaluated with any role - Purpose: Otherwise unknown
            !addresses.counts.is_empty() || !replicas.counts.is_empty()
        }
        // The deprecated name rule - Purpose: Newer tools say chief
        "no_master_role" => {
            // Loop block: each fact - Purpose: Find the deprecated name
            for fact in &facts.facts {
                // Conditional block: a master role or task - Purpose: Report it once per source
                if fact.name == "role_addresses:master" || fact.name == "role_replicas:master" || (fact.name == "task_type" && fact.value == FactValue::Text("master".into())) {
                    // Record it - Purpose: Name the source
                    problems.push(format!("the deprecated master entry is used in {}", fact.source));
                }
            }
            // Drop repeats - Purpose: One message per source
            problems.dedup();
            // Evaluated with any role - Purpose: Otherwise unknown
            !addresses.counts.is_empty() || !replicas.counts.is_empty() || !types.is_empty()
        }
        // The repeated address rule - Purpose: Two tasks cannot share a port
        "unique_addresses" => {
            // Remember source and address - Purpose: Detect repeats
            let mut seen = BTreeSet::new();
            // Loop block: each address - Purpose: Report repeats
            for fact in facts.facts.iter().filter(|fact| fact.name.starts_with("address:")) {
                // Conditional block: already seen in this source - Purpose: Report it
                if let FactValue::Text(address) = &fact.value && !seen.insert((fact.source.clone(), address.clone())) {
                    // Record it - Purpose: Name the source
                    problems.push(format!("address {address} appears twice in {}", fact.source));
                }
            }
            // Evaluated with any address - Purpose: Otherwise unknown
            !seen.is_empty()
        }
        // The address list rule - Purpose: Machines must see the same cluster
        "cluster_addresses_agree" => {
            // Role then source - Purpose: Compare lists
            let mut lists: BTreeMap<&str, BTreeMap<&str, Vec<&str>>> = BTreeMap::new();
            // Loop block: each address - Purpose: Build the lists
            for fact in &facts.facts {
                // Conditional block: an address fact - Purpose: Add it
                if let (Some(role), FactValue::Text(address)) = (fact.name.strip_prefix("address:"), &fact.value) {
                    // Keep order - Purpose: Order gives the index
                    lists.entry(role).or_default().entry(&fact.source).or_default().push(address);
                }
            }
            // Track comparisons - Purpose: Unknown without two sources
            let mut compared = false;
            // Loop block: each role - Purpose: All lists must be equal
            for (role, sources) in &lists {
                // Two sources allow comparison - Purpose: Otherwise nothing to do
                compared |= sources.len() > 1;
                // Conditional block: unequal lists - Purpose: Report them
                if sources.values().any(|list| Some(list) != sources.values().next()) {
                    // Record it - Purpose: Name the sources
                    problems.push(format!("the {role} address list differs between {}", sources.keys().copied().collect::<Vec<_>>().join(" and ")));
                }
            }
            // Evaluated with two sources - Purpose: Otherwise unknown
            compared
        }
        // The role count rule - Purpose: Paid machines must match listed machines
        "role_counts_agree" => {
            // All role lists - Purpose: Both kinds
            let tables: Vec<(&String, &BTreeMap<String, u64>)> = addresses.counts.iter().chain(&replicas.counts).collect();
            // All role names - Purpose: Union
            let roles: BTreeSet<&String> = tables.iter().flat_map(|(_, roles)| roles.keys()).collect();
            // Loop block: each role - Purpose: Compare its counts
            for role in &roles {
                // A missing role counts as zero - Purpose: Except the optional evaluator
                let values: Vec<(u64, &str)> = tables.iter().filter_map(|(source, table)| match table.get(*role) { Some(count) => Some((*count, source.as_str())), None if role.as_str() == "evaluator" => None, None => Some((0, source.as_str())) }).collect();
                // Record differences - Purpose: Name the sources
                problems.extend(rules_same(&format!("the {role} count"), &values));
            }
            // Evaluated with two lists - Purpose: One list cannot disagree
            tables.len() > 1
        }
        // The remaining rule - Purpose: The first worker pool
        _ => {
            // First pool counts - Purpose: Per source
            let values = facts.facts_numbers("primary_pool_replicas");
            // Loop block: each value - Purpose: Must be exactly one
            for (count, source) in values.iter().filter(|(count, _)| *count != 1) {
                // Record it - Purpose: Name the source
                problems.push(format!("the first worker pool in {source} has {count} replicas"));
            }
            // Evaluated with pools - Purpose: Otherwise unknown
            !values.is_empty()
        }
    };
    // Return the answer - Purpose: Done
    rules_verdict(evaluated, problems)
}

// Define a function called rules_arithmetic_rule - Purpose: The rules about counts, sizes and strategies
fn rules_arithmetic_rule(name: &str, facts: &FactSet, policy: &Policy) -> Verdict {
    // Short lookup - Purpose: Unanimous values only
    let agreed = |fact: &str| facts.facts_agreed_number(fact);
    // Agreement check - Purpose: Shared by three rules
    let number_agreement = |fact: &str| rules_verdict(facts.facts_numbers(fact).len() > 1, rules_same(fact, &facts.facts_numbers(fact)).into_iter().collect());
    // Launchers that start one process per device - Purpose: TensorFlow differs
    let one_per_accelerator = !facts.facts_texts("launcher").is_empty() && facts.facts_texts("launcher").iter().all(|(value, _)| *value == "torchrun" || *value == "slurm") && !rules_is_tensorflow(facts);
    // Match the rule - Purpose: One block each
    match name {
        // Compare node counts - Purpose: All sources
        "node_count_agrees" => number_agreement("node_count"),
        // Compare process counts - Purpose: All sources
        "processes_per_node_agrees" => number_agreement("processes_per_node"),
        // Compare accelerator counts - Purpose: All sources
        "accelerators_agree" => number_agreement("accelerators_per_node"),
        // The world size rule - Purpose: Compare declared with computed
        "world_size_matches" => {
            // Declared values - Purpose: Per source
            let declared = facts.facts_numbers("world_size");
            // Compute the expected value - Purpose: Team formula or the plain product
            let expected = match &policy.world_size_formula {
                // Use the formula - Purpose: Already syntax checked
                Some(formula) => formula_evaluate(formula, &agreed).ok().flatten(),
                // Use the product - Purpose: Standard meaning
                None => agreed("node_count").zip(agreed("processes_per_node")).and_then(|(a, b)| a.checked_mul(b)),
            };
            // Match what is known - Purpose: Need both sides
            match expected {
                // Compare - Purpose: Name the source
                Some(expected) => rules_verdict(!declared.is_empty(), declared.iter().filter(|(value, _)| *value != expected).map(|(value, source)| format!("world size {value} in {source} but the other settings give {expected}")).collect()),
                // Missing values - Purpose: Never guessed
                None => Verdict::Unknown,
            }
        }
        // The process limit rule - Purpose: Processes cannot share a device by accident
        "processes_within_accelerators" => match (agreed("processes_per_node"), agreed("accelerators_per_node")) {
            // A machine without accelerators - Purpose: Nothing to exceed
            (_, Some(0)) => Verdict::NotApplicable,
            // Compare - Purpose: Report excess
            (Some(processes), Some(accelerators)) => rules_verdict(true, (processes > accelerators).then(|| format!("{processes} processes per node but {accelerators} accelerators per node")).into_iter().collect()),
            // Missing values - Purpose: Never guessed
            _ => Verdict::Unknown,
        },
        // The idle device rule - Purpose: Paid devices should work
        "no_idle_accelerators" => match (agreed("processes_per_node"), agreed("accelerators_per_node")) {
            // Other launchers - Purpose: One process may drive many devices
            _ if !one_per_accelerator => Verdict::NotApplicable,
            // Compare - Purpose: Report idle devices
            (Some(processes), Some(accelerators)) => rules_verdict(true, (processes < accelerators).then(|| format!("processes per node is {processes}, which leaves {} of {accelerators} accelerators idle", accelerators - processes)).into_iter().collect()),
            // Missing values - Purpose: Never guessed
            _ => Verdict::Unknown,
        },
        // The launcher rule - Purpose: One torchrun per node
        "one_launcher_per_node" => {
            // Conditional block: only Slurm with torchrun - Purpose: Other jobs are unaffected
            if facts.facts_texts("slurm").is_empty() || facts.facts_texts("torchrun").is_empty() {
                // Return - Purpose: Not this job
                return Verdict::NotApplicable;
            }
            // Too many per node - Purpose: Each starts its own processes
            let mut problems: Vec<String> = facts.facts_numbers("slurm_tasks_per_node").iter().filter(|(value, _)| *value > 1).map(|(value, source)| format!("{value} torchrun launchers per node in {source}")).collect();
            // Loop block: total tasks - Purpose: More tasks than nodes also means extra launchers
            for (tasks, source) in facts.facts_numbers("slurm_tasks") {
                // Conditional block: more tasks than nodes - Purpose: Report it
                if agreed("node_count").is_some_and(|nodes| tasks > nodes) {
                    // Record it - Purpose: Name the source
                    problems.push(format!("{tasks} Slurm tasks in {source} exceed the node count"));
                }
            }
            // Return the answer - Purpose: Unknown without task counts
            rules_verdict(!facts.facts_numbers("slurm_tasks_per_node").is_empty() || !facts.facts_numbers("slurm_tasks").is_empty(), problems)
        }
        // The batch rules - Purpose: Both need the replica count
        "global_batch_divisible" | "batch_sizes_consistent" => {
            // Global size - Purpose: Stated
            let global = agreed("global_batch_size");
            // Per replica size - Purpose: Stated
            let per_replica = agreed("per_replica_batch_size");
            // Match what is known - Purpose: Each rule needs its own values
            match (global, rules_replica_count(facts)) {
                // Divisibility - Purpose: Report remainder
                (Some(global), Some(replicas)) if replicas > 0 && name == "global_batch_divisible" => rules_verdict(true, (global % replicas != 0).then(|| format!("global batch {global} does not divide evenly by {replicas} replicas")).into_iter().collect()),
                // Consistency - Purpose: Report the product
                (Some(global), Some(replicas)) if replicas > 0 && per_replica.is_some() => rules_verdict(true, (per_replica.and_then(|size| size.checked_mul(replicas)) != Some(global)).then(|| format!("global batch {global} is not per replica batch {} times {replicas} replicas", per_replica.unwrap_or(0))).into_iter().collect()),
                // Missing values - Purpose: Never guessed
                _ => Verdict::Unknown,
            }
        }
        // No other names reach here - Purpose: Defensive default
        _ => Verdict::Unknown,
    }
}

// Define a function called rules_strategy_rule - Purpose: The rules that concern the TensorFlow strategy
fn rules_strategy_rule(name: &str, facts: &FactSet) -> Verdict {
    // Strategies in job specs - Purpose: With sources
    let job = facts.facts_texts("strategy");
    // Strategies in code - Purpose: With sources
    let code = facts.facts_texts("code_strategy");
    // Distinct code names - Purpose: Branching code has several
    let code_names: BTreeSet<&str> = code.iter().map(|(value, _)| *value).collect();
    // Drop module prefixes - Purpose: tf.distribute.X means X
    let plain = |value: &str| value.rsplit('.').next().unwrap_or(value).to_string();
    // Match the rule - Purpose: One block each
    match name {
        // Compare names - Purpose: Both must exist
        "strategy_agrees" => rules_verdict(!job.is_empty() && !code.is_empty(), job.iter().filter(|(value, _)| !code.is_empty() && !code_names.contains(plain(value).as_str())).map(|(value, source)| format!("{source} says {value} but the code constructs {}", code_names.iter().copied().collect::<Vec<_>>().join(" and "))).collect()),
        // The shape rule - Purpose: Some strategies need a certain cluster
        "strategy_fits_cluster" => {
            // Start with job strategies - Purpose: Stated
            let mut chosen: BTreeSet<String> = job.iter().map(|(value, _)| plain(value)).collect();
            // Conditional block: unambiguous code strategy - Purpose: Branching code is not judged
            if code_names.len() == 1 {
                // Add it - Purpose: One choice only
                chosen.extend(code_names.iter().map(|value| value.to_string()));
            }
            // Node counts - Purpose: Any source
            let nodes = facts.facts_numbers("node_count");
            // A role list was given - Purpose: Needed for servers
            let has_roles = !facts.facts_texts("role_set").is_empty();
            // Any parameter server - Purpose: Presence only
            let servers: u64 = facts.facts.iter().filter(|fact| fact.name == "role_addresses:ps" || fact.name == "role_replicas:ps").filter_map(|fact| match fact.value { FactValue::Number(value) => Some(value.min(1)), FactValue::Text(_) => None }).sum();
            // Collect problems - Purpose: Report all
            let mut problems = Vec::new();
            // Track judgements - Purpose: Unknown without any
            let mut evaluated = false;
            // Loop block: each chosen strategy - Purpose: Judge its shape
            for strategy in &chosen {
                // Match the strategy family - Purpose: Each has one requirement
                match strategy.as_str() {
                    // Single machine strategies - Purpose: They cannot span nodes
                    "MirroredStrategy" | "OneDeviceStrategy" | "CentralStorageStrategy" if !nodes.is_empty() => {
                        // Judged - Purpose: Node count known
                        evaluated = true;
                        // Conditional block: several nodes - Purpose: These run on one machine
                        if nodes.iter().any(|(value, _)| *value > 1) || servers > 0 {
                            // Record it - Purpose: Name the sources
                            problems.push(format!("{strategy} runs on one machine but the settings give {}", rules_listing(&nodes)));
                        }
                    }
                    // The parameter server strategy - Purpose: It needs servers
                    "ParameterServerStrategy" if has_roles => {
                        // Judged - Purpose: Roles known
                        evaluated = true;
                        // Conditional block: no servers - Purpose: Parameters need a home
                        if servers == 0 {
                            // Record it - Purpose: Requirement
                            problems.push("ParameterServerStrategy needs at least one ps role".into());
                        }
                    }
                    // The multi worker strategy - Purpose: It has no servers
                    "MultiWorkerMirroredStrategy" if has_roles => {
                        // Judged - Purpose: Roles known
                        evaluated = true;
                        // Conditional block: servers present - Purpose: They would sit idle
                        if servers > 0 {
                            // Record it - Purpose: Requirement
                            problems.push("MultiWorkerMirroredStrategy does not use ps roles".into());
                        }
                    }
                    // Nothing to judge - Purpose: Missing facts or other strategy
                    _ => {}
                }
            }
            // Return the answer - Purpose: Done
            rules_verdict(evaluated, problems)
        }
        // The dataset rule - Purpose: The TensorFlow silent slowdown
        _ => {
            // Conditional block: without code there is nothing to read - Purpose: Say unknown
            if facts.facts_texts("code").is_empty() {
                // Return - Purpose: No code given
                return Verdict::Unknown;
            }
            // Conditional block: no multiple replica strategy - Purpose: Nothing to distribute
            if !code.iter().any(|(value, _)| ["MirroredStrategy", "MultiWorkerMirroredStrategy", "TPUStrategy", "CentralStorageStrategy"].contains(value)) {
                // Return - Purpose: Rule does not concern this code
                return Verdict::NotApplicable;
            }
            // Conditional block: the dataset is distributed or fit does it - Purpose: Both are correct
            if !facts.facts_texts("code_distributes").is_empty() || !facts.facts_texts("code_fit").is_empty() {
                // Return - Purpose: Correct
                return Verdict::Passed;
            }
            // Return a finding for a custom loop - Purpose: Otherwise unknown
            rules_verdict(false, facts.facts_texts("code_custom_loop").iter().map(|(_, source)| format!("{source} trains in a custom loop under {} and never distributes its dataset", code_names.iter().copied().collect::<Vec<_>>().join(" and "))).collect())
        }
    }
}

// Define a function called rules_evaluate - Purpose: Run every rule and apply the policy
pub fn rules_evaluate(facts: &FactSet, policy: &Policy) -> Vec<RuleResult> {
    // Loop over every rule - Purpose: Each gives exactly one result
    let mut results: Vec<RuleResult> = rules_all().enumerate().map(|(position, (name, meaning))| {
        // Idle devices waste money but still train - Purpose: Warning by default
        let default_severity = if name == "no_idle_accelerators" { "warning" } else { "error" };
        // Apply the policy - Purpose: Team choice
        let severity = policy.severity.get(name).cloned().unwrap_or_else(|| default_severity.to_string());
        // Match the rule family - Purpose: Call the right function
        let verdict = match position {
            // Cluster rules - Purpose: First group
            0..=8 => rules_cluster_rule(name, facts, policy),
            // Arithmetic rules - Purpose: Second group
            9..=17 => rules_arithmetic_rule(name, facts, policy),
            // Strategy rules - Purpose: Third group
            _ => rules_strategy_rule(name, facts),
        };
        // Match the verdict - Purpose: Spell status and message
        let (status, message) = match verdict {
            // Disabled wins - Purpose: Still shown
            _ if policy.disabled_rules.iter().any(|rule| rule == name) => ("disabled", "disabled by the policy".to_string()),
            // Passed - Purpose: Show what was checked
            Verdict::Passed => ("passed", meaning.to_string()),
            // Failed - Purpose: Show why
            Verdict::Failed(reason) => ("failed", reason),
            // Required rules fail - Purpose: Team choice
            Verdict::Unknown | Verdict::NotApplicable if policy.required_rules.iter().any(|rule| rule == name) => ("failed", "required by the policy but the inputs do not allow it to be checked".to_string()),
            // Unknown - Purpose: Never guessed
            Verdict::Unknown => ("unknown", "a needed value is not in the inputs".to_string()),
            // Not applicable - Purpose: Informative
            Verdict::NotApplicable => ("not_applicable", "this job is not concerned".to_string()),
        };
        // Return the result - Purpose: One per rule
        RuleResult { rule: name.to_string(), status: status.to_string(), severity, message }
    // Collect the results - Purpose: Keep the rule order
    }).collect();
    // Conditional block: nothing was judged - Purpose: An empty check must never pass
    if !results.iter().any(|result| result.status == "passed" || result.status == "failed") {
        // Add the finding - Purpose: Gate stays closed
        results.push(RuleResult { rule: "nothing_checked".into(), status: "failed".into(), severity: "error".into(), message: "no rule could be evaluated from these inputs".into() });
    }
    // Return the results - Purpose: Done
    results
}
