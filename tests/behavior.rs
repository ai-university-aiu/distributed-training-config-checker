//! Chicago School tests: real readers and rules on real content.
// Use the shared helpers - Purpose: Avoid repeating the fake
mod common;
// Import the helpers - Purpose: Short names in tests
use common::{run, status};

// A consistent cluster description - Purpose: Shared fixture
const TF_CONFIG: &str = r#"{"cluster":{"chief":["a:2222"],"worker":["b:2222","c:2222"]},"task":{"type":"worker","index":1}}"#;
// A matching worker pool file - Purpose: Shared fixture
const POOLS: &str = r#"{"workerPoolSpecs":[{"replicaCount":"1","machineSpec":{"acceleratorType":"NVIDIA_T4","acceleratorCount":4}},{"replicaCount":"2","machineSpec":{"acceleratorType":"NVIDIA_T4","acceleratorCount":4}}]}"#;

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Agreement across two files passes
fn consistent_cluster_and_pools_pass() {
    // Check both files - Purpose: Act
    let (execution, _) = run(&[("t", TF_CONFIG), ("p", POOLS)], &["check", "--input", "t", "--input", "p"]);
    // Expect success - Purpose: No mismatch
    assert_eq!(execution.exit_code, 0, "{}{}", execution.output, execution.error);
    // Expect the comparison - Purpose: It really ran
    assert_eq!(status(&execution, "role_counts_agree"), "passed");
    // Expect the index rule - Purpose: Index one of two
    assert_eq!(status(&execution, "task_index_in_range"), "passed");
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: The central gap
fn pool_count_mismatch_names_both_files() {
    // Ask for four workers - Purpose: Two addresses exist
    let pools = POOLS.replace("\"replicaCount\":\"2\"", "\"replicaCount\":\"4\"");
    // Check - Purpose: Act
    let (execution, _) = run(&[("t.json", TF_CONFIG), ("p.json", &pools)], &["check", "--input", "t.json", "--input", "p.json"]);
    // Expect a finding - Purpose: Gate fails
    assert_eq!(execution.exit_code, 1);
    // Expect the rule - Purpose: Counts differ
    assert_eq!(status(&execution, "role_counts_agree"), "failed");
    // Expect sources - Purpose: Name the source
    assert!(execution.output.contains("t.json") && execution.output.contains("p.json"));
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Cluster rules
fn task_index_two_chiefs_master_and_duplicates_fail() {
    // A broken cluster - Purpose: Several defects
    let text = r#"{"cluster":{"chief":["a:1","a:1"],"master":["m:1"],"worker":["b:1"]},"task":{"type":"worker","index":1}}"#;
    // Check - Purpose: Act
    let (execution, _) = run(&[("t", text)], &["check", "--input", "t"]);
    // Loop over rules - Purpose: Each must fail
    for rule in ["task_index_in_range", "single_chief", "no_master_role", "unique_addresses"] {
        // Expect failure - Purpose: Defect found
        assert_eq!(status(&execution, rule), "failed", "{rule}");
    // End - Purpose: End
    }
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Allowed and present task types
fn task_type_rules() {
    // A misspelled type - Purpose: Common mistake
    let text = r#"{"cluster":{"worker":["b:1"]},"task":{"type":"wroker","index":0}}"#;
    // Check - Purpose: Act
    let (execution, _) = run(&[("t", text)], &["check", "--input", "t"]);
    // Expect failure - Purpose: Unknown type
    assert_eq!(status(&execution, "task_type_allowed"), "failed");
    // Expect failure - Purpose: No addresses
    assert_eq!(status(&execution, "task_type_in_cluster"), "failed");
    // An evaluator - Purpose: It may be outside the cluster
    let evaluator = r#"{"cluster":{"worker":["b:1"]},"task":{"type":"evaluator","index":0}}"#;
    // Check - Purpose: Act
    let (execution, _) = run(&[("t", evaluator)], &["check", "--input", "t"]);
    // Expect success - Purpose: No false alarm
    assert_eq!(execution.exit_code, 0, "{}", execution.output);
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: One process on four GPUs
fn torchrun_default_process_count_leaves_gpus_idle() {
    // The team expects eight processes - Purpose: Declared world size
    let job = "machine:\n  accelerators_per_node: 4\n  node_count: 2\nworld_size: 8\n";
    // The flag sits after the script - Purpose: It belongs to the script
    let command = "torchrun --nnodes=2 --node-rank=0 train.py --nproc-per-node 4\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("j.yaml", job), ("c.sh", command)], &["check", "--input", "j.yaml", "--input", "c.sh"]);
    // Expect failure - Purpose: Two times one is not eight
    assert_eq!(status(&execution, "world_size_matches"), "failed", "{}", execution.output);
    // Expect the warning - Purpose: Three GPUs idle
    assert_eq!(status(&execution, "no_idle_accelerators"), "failed");
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Equals signs, underscores, continuations and lists
fn torchrun_forms_and_node_rank() {
    // A JSON argument list - Purpose: Rank two of two nodes
    let command = r#"["torchrun","--nnodes","2","--nproc_per_node=8","--node_rank","2","t.py"]"#;
    // Four GPUs - Purpose: Eight processes are too many
    let job = "machine: {accelerators_per_node: 4}\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("c.json", command), ("j", job)], &["check", "--input", "c.json", "--input", "j"]);
    // Expect failure - Purpose: Eight exceeds four
    assert_eq!(status(&execution, "processes_within_accelerators"), "failed", "{}", execution.output);
    // Expect failure - Purpose: Rank out of range
    assert_eq!(status(&execution, "task_index_in_range"), "failed");
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Shell variables and auto counts
fn unresolved_values_are_unknown_not_guessed() {
    // Both values come later - Purpose: Not knowable now
    let command = "torchrun --nnodes=$NODES --nproc-per-node=gpu t.py\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("c", command)], &["check", "--input", "c"]);
    // Expect the finding - Purpose: An empty check is not a pass
    assert_eq!(status(&execution, "nothing_checked"), "failed", "{}", execution.output);
    // Expect unknown - Purpose: Never guessed
    assert_eq!(status(&execution, "world_size_matches"), "unknown");
    // Expect failure - Purpose: Gate stays closed
    assert_eq!(execution.exit_code, 1);
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Slurm with torchrun
fn slurm_directives_and_launchers() {
    // Two faults - Purpose: Node counts differ and four launchers
    let script = "#!/bin/bash\n#SBATCH --nodes=2\n#SBATCH --ntasks-per-node=4\n#SBATCH --gres=gpu:a100:4\nsrun torchrun --nnodes=3 \\\n  --nproc-per-node=4 train.py\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("s.sh", script)], &["check", "--input", "s.sh"]);
    // Expect failure - Purpose: Two against three
    assert_eq!(status(&execution, "node_count_agrees"), "failed", "{}", execution.output);
    // Expect failure - Purpose: Four launchers per node
    assert_eq!(status(&execution, "one_launcher_per_node"), "failed");
    // A correct script - Purpose: Follows Slurm
    let good = "#SBATCH -N 2\n#SBATCH --ntasks-per-node=1\n#SBATCH --gpus-per-node=4\nsrun torchrun --nnodes=$SLURM_NNODES --nproc-per-node=4 train.py\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("s.sh", good)], &["check", "--input", "s.sh"]);
    // Expect success - Purpose: No false alarm
    assert_eq!(execution.exit_code, 0, "{}", execution.output);
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Plain Slurm variables
fn slurm_variables_without_torchrun_check_world_size() {
    // Six tasks for eight places - Purpose: Inconsistent
    let text = "SLURM_NNODES=2\nSLURM_NTASKS_PER_NODE=4\nSLURM_NTASKS=6\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("v.env", text)], &["check", "--input", "v.env"]);
    // Expect failure - Purpose: Six is not eight
    assert_eq!(status(&execution, "world_size_matches"), "failed", "{}", execution.output);
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Global and per replica batch
fn batch_rules() {
    // Global confused with per replica - Purpose: Common mistake
    let job = "machine: {node_count: 2, processes_per_node: 4, accelerators_per_node: 4}\nbatch: {global_size: 100, per_replica_size: 100}\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("j", job)], &["check", "--input", "j"]);
    // Expect failure - Purpose: Hundred by eight
    assert_eq!(status(&execution, "global_batch_divisible"), "failed", "{}", execution.output);
    // Expect failure - Purpose: Product differs
    assert_eq!(status(&execution, "batch_sizes_consistent"), "failed");
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: The TensorFlow case
fn code_without_distributed_dataset_fails() {
    // The call appears only in a comment - Purpose: Comments are ignored
    let code = "import tensorflow as tf\nstrategy = tf.distribute.MirroredStrategy()\nfor x in ds:\n    with tf.GradientTape() as tape:\n        pass  # experimental_distribute_dataset\n";
    // The job asks for another strategy - Purpose: Disagreement
    let job = "strategy: MultiWorkerMirroredStrategy\nmachine: {node_count: 2}\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("j", job), ("train.py", code)], &["check", "--input", "j", "--code", "train.py"]);
    // Loop over rules - Purpose: Each must fail
    for rule in ["dataset_distributed", "strategy_agrees", "strategy_fits_cluster"] {
        // Expect failure - Purpose: Defect found
        assert_eq!(status(&execution, rule), "failed", "{rule}: {}", execution.output);
    // End - Purpose: End
    }
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: No false alarm
fn keras_fit_and_distributed_loop_pass() {
    // Two correct programs - Purpose: Both distribute
    for code in ["s = tf.distribute.MirroredStrategy()\nmodel.fit(ds)\n", "s = tf.distribute.MirroredStrategy()\nd = s.experimental_distribute_dataset(ds)\nwith tf.GradientTape() as t:\n    pass\n"] {
        // Input is missing - Purpose: Code alone still needs it
        let (execution, _) = run(&[("train.py", code)], &["check", "--code", "train.py", "--input", "j"]);
        // Expect unreadable - Purpose: Missing file
        assert_eq!(execution.exit_code, 3);
        // Check - Purpose: Act
        let (execution, _) = run(&[("j", "framework: tensorflow\n"), ("train.py", code)], &["check", "--code", "train.py", "--input", "j"]);
        // Expect pass - Purpose: Distributed
        assert_eq!(status(&execution, "dataset_distributed"), "passed", "{}", execution.output);
    // End - Purpose: End
    }
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Strategy fits cluster
fn parameter_server_needs_servers() {
    // No parameter servers - Purpose: Broken
    let job = "strategy: ParameterServerStrategy\nroles:\n  - {name: worker, replica_count: 2}\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("j", job)], &["check", "--input", "j"]);
    // Expect failure - Purpose: Nothing holds parameters
    assert_eq!(status(&execution, "strategy_fits_cluster"), "failed", "{}", execution.output);
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Worker pool rules
fn primary_pool_and_pool_accelerators() {
    // Two chiefs and unequal GPUs - Purpose: Broken
    let pools = r#"{"jobSpec":{"workerPoolSpecs":[{"replicaCount":2,"machineSpec":{"acceleratorCount":4}},{"replicaCount":1,"machineSpec":{"acceleratorCount":8}}]}}"#;
    // Check - Purpose: Act
    let (execution, _) = run(&[("p", pools)], &["check", "--input", "p"]);
    // Expect failure - Purpose: Two replicas
    assert_eq!(status(&execution, "primary_pool_single_replica"), "failed", "{}", execution.output);
    // Expect failure - Purpose: Four against eight
    assert_eq!(status(&execution, "accelerators_agree"), "failed");
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: The policy file
fn policy_disables_lowers_requires_and_computes() {
    // One extra coordinator process - Purpose: Unusual launcher
    let job = "machine: {node_count: 2, processes_per_node: 4}\nworld_size: 9\n";
    // The team formula - Purpose: Declared
    let formula = "world_size_formula: node_count * processes_per_node + 1\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("j", job), ("p", formula)], &["check", "--input", "j", "--policy", "p"]);
    // Expect pass - Purpose: Formula used
    assert_eq!(status(&execution, "world_size_matches"), "passed", "{}", execution.output);
    // Lower one and require one - Purpose: Policy effects
    let lowered = "severity: {world_size_matches: warning}\nrequired_rules: [global_batch_divisible]\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("j", job), ("p", lowered)], &["check", "--input", "j", "--policy", "p"]);
    // Expect failure - Purpose: Required but unknown
    assert_eq!(status(&execution, "global_batch_divisible"), "failed");
    // Disable rules - Purpose: Nothing left
    let disabled = "disabled_rules: [world_size_matches, processes_per_node_agrees, node_count_agrees]\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("j", job), ("p", disabled)], &["check", "--input", "j", "--policy", "p"]);
    // Expect disabled - Purpose: Shown in the report
    assert_eq!(status(&execution, "world_size_matches"), "disabled");
    // Broken policies - Purpose: Each refused
    for bad in ["colour: red\n", "disabled_rules: [no_such_rule]\n", "world_size_formula: node_count +\n", "world_size_formula: os\n", "severity: {single_chief: maybe}\n"] {
        // Check - Purpose: Act
        let (execution, _) = run(&[("j", job), ("p", bad)], &["check", "--input", "j", "--policy", "p"]);
        // Expect refusal - Purpose: Schema error
        assert_eq!(execution.exit_code, 2, "{bad}");
    // End - Purpose: End
    }
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Refusals and their codes
fn hostile_and_broken_inputs() {
    // Deep nesting - Purpose: Beyond the limit
    let deep = format!("{}{}", "[".repeat(100), "]".repeat(100));
    // Deep YAML - Purpose: Beyond the limit
    let deep_yaml = format!("a: {deep}");
    // List of bad documents - Purpose: With expected codes
    let cases: [(&str, i32); 11] = [
        // Duplicate JSON key - Purpose: Refused
        (r#"{"cluster":{"worker":["a:1"],"worker":["b:1"]}}"#, 2),
        // Duplicate YAML key - Purpose: Refused
        ("world_size: 1\nworld_size: 2\n", 2),
        // YAML alias - Purpose: Refused
        ("a: &x [1]\nb: *x\n", 2),
        // Unknown job key - Purpose: Refused
        ("colour: red\n", 2),
        // Negative number - Purpose: Refused
        ("world_size: -4\n", 2),
        // Huge number - Purpose: Refused
        ("world_size: 99999999999999999999\n", 2),
        // Wrong type - Purpose: Refused
        (r#"{"cluster": 3}"#, 2),
        // Broken JSON - Purpose: Unreadable
        ("{\"cluster\": ", 3),
        // Deep JSON - Purpose: Unreadable
        (&deep, 3),
        // Deep YAML - Purpose: Unreadable
        (&deep_yaml, 3),
        // Empty file - Purpose: Unreadable
        ("", 3),
    // End of list - Purpose: End
    ];
    // Loop over cases - Purpose: Each has its code
    for (text, code) in cases {
        // Check - Purpose: Act
        let (execution, _) = run(&[("j", text)], &["check", "--input", "j"]);
        // Expect the code - Purpose: Contract
        assert_eq!(execution.exit_code, code, "{}: {}", &text[..text.len().min(40)], execution.error);
    // End - Purpose: End
    }
    // Unclosed string - Purpose: Unreadable code
    let (execution, _) = run(&[("j", "x"), ("c.py", "a = 'open\n")], &["check", "--input", "j", "--format", "slurm_variables", "--code", "c.py"]);
    // Expect unreadable - Purpose: Contract
    assert_eq!(execution.exit_code, 3);
    // Bad command lines - Purpose: Usage errors
    for arguments in [vec!["check"], vec!["nonsense"], vec!["check", "--input", "j", "--format", "xml"], vec!["explain", "--input", "j", "--rule", "no_such_rule"]] {
        // Run - Purpose: Act
        let (execution, _) = run(&[("j", "world_size: 1\n")], &arguments);
        // Expect two - Purpose: Contract
        assert_eq!(execution.exit_code, 2, "{arguments:?}");
    // End - Purpose: End
    }
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Other commands
fn explain_list_rules_text_and_help() {
    // Explain one rule - Purpose: Act
    let (execution, _) = run(&[("t", TF_CONFIG)], &["explain", "--input", "t", "--rule", "task_index_in_range"]);
    // Expect facts - Purpose: With sources
    assert!(execution.exit_code == 0 && execution.output.contains("passed") && execution.output.contains("task_index") && execution.output.contains("from t"), "{}", execution.output);
    // List rules - Purpose: Act
    let (execution, _) = run(&[], &["list_rules"]);
    // Expect names - Purpose: All rules
    assert!(execution.exit_code == 0 && execution.output.contains("dataset_distributed"));
    // Text report - Purpose: Act
    let (execution, _) = run(&[("t", TF_CONFIG)], &["check", "--input", "t", "--output_format", "text"]);
    // Expect text - Purpose: Readable
    assert!(execution.output.starts_with("status: passed"), "{}", execution.output);
    // Help - Purpose: Act
    let (execution, _) = run(&[], &["--help"]);
    // Expect usage - Purpose: Success
    assert!(execution.exit_code == 0 && execution.output.contains("check"));
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: The launcher option is compared too
fn launcher_option_and_auto_formats() {
    // Two processes on four GPUs - Purpose: Slurm named
    let job = "launcher: slurm\nmachine: {accelerators_per_node: 4, processes_per_node: 2}\n";
    // Override launcher - Purpose: Act
    let (execution, _) = run(&[("j", job)], &["check", "--input", "j", "--launcher", "torchrun"]);
    // Expect warning - Purpose: Idle
    assert_eq!(status(&execution, "no_idle_accelerators"), "failed", "{}", execution.output);
    // Expect success - Purpose: Warnings do not fail
    assert_eq!(execution.exit_code, 0);
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: No trivial pass
fn one_source_cannot_agree_with_itself() {
    // One number only - Purpose: Act
    let (execution, _) = run(&[("j", "machine: {node_count: 2}\n")], &["check", "--input", "j"]);
    // Expect unknown - Purpose: Nothing compared
    assert_eq!(status(&execution, "node_count_agrees"), "unknown", "{}", execution.output);
    // Expect the finding - Purpose: Gate stays closed
    assert_eq!(status(&execution, "nothing_checked"), "failed");
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Slurm short forms and non commands
fn attached_short_options_and_mentions_of_torchrun() {
    // Six tasks for eight places - Purpose: No real command
    let script = "#SBATCH -N2\n#SBATCH -n6\n#SBATCH --ntasks-per-node=4\nwhich torchrun\n";
    // Check - Purpose: Act
    let (execution, _) = run(&[("s", script)], &["check", "--input", "s"]);
    // Expect failure - Purpose: Short forms read
    assert_eq!(status(&execution, "world_size_matches"), "failed", "{}", execution.output);
    // Expect not applicable - Purpose: Nothing was launched
    assert_eq!(status(&execution, "one_launcher_per_node"), "not_applicable");
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Terminal safety
fn text_outputs_carry_no_control_characters() {
    // An escape sequence in an address - Purpose: Hostile
    let text = "{\"cluster\":{\"worker\":[\"a\\u001b[2J\",\"a\\u001b[2J\"]}}";
    // Both text forms - Purpose: Each checked
    for arguments in [vec!["check", "--input", "t", "--output_format", "text"], vec!["explain", "--input", "t", "--rule", "unique_addresses"]] {
        // Run - Purpose: Act
        let (execution, _) = run(&[("t", text)], &arguments);
        // Expect it cleaned - Purpose: Safe to print
        assert!(execution.output.contains("appears twice") && !execution.output.contains('\u{1b}'), "{:?}", execution.output);
    // End - Purpose: End
    }
// End - Purpose: End
}

// Mark a test - Purpose: Run by cargo
#[test]
// Define the test - Purpose: Nesting without brackets
fn deep_block_yaml_is_refused() {
    // Five thousand levels - Purpose: Hostile
    let text = "- ".repeat(5000);
    // Check - Purpose: Act
    let (execution, _) = run(&[("j", &text)], &["check", "--input", "j"]);
    // Expect unreadable - Purpose: Bounded
    assert_eq!(execution.exit_code, 3, "{}", execution.error);
// End - Purpose: End
}
