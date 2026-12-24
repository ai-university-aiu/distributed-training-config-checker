<h1 align="center">Distributed Training Config Checker</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache--2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-green?style=for-the-badge" alt="version 0.1.0">
</p>

Finds where the files of a distributed training job disagree with each other, before the job is launched. It reads them as data and never runs any of them.

The training code picks a strategy, the job specification says how many machines to start, `TF_CONFIG` lists their addresses, and the launcher says how many processes each one runs. Nothing forces these to agree, and a mistake can mean a hang or paid-for hardware that sits idle.

## What it reads

| Input | Example |
|---|---|
| Its own job specification (YAML or JSON) | framework, strategy, roles, machine, world size, batch |
| `TF_CONFIG` JSON | cluster addresses and task |
| Vertex AI custom job | `workerPoolSpecs` |
| torchrun | command line or JSON argument list |
| Slurm | batch script or `SLURM_` variables |
| Python training code (`--code`) | TensorFlow strategy and dataset distribution |

It checks task type and index, chief and master entries, addresses, role counts, node, process and accelerator counts, world size, batch sizes and strategy fit. A value that is not in the inputs is reported as `unknown`, never guessed, and a run that could check nothing fails.

## Build and use

```
cargo build --release
cargo test

target/release/distributed_training_config_checker check --input conformance/inputs/job_spec.json --input conformance/inputs/torchrun_one_process.sh --output_format text
target/release/distributed_training_config_checker check --input conformance/inputs/tf_config_good.json --input conformance/inputs/worker_pools_short.json
target/release/distributed_training_config_checker check --input conformance/inputs/job_spec_tensorflow.json --code conformance/inputs/train_not_distributed.py
target/release/distributed_training_config_checker explain --input conformance/inputs/job_spec.json --rule world_size_matches
target/release/distributed_training_config_checker list_rules
```

Exit codes: 0 success, 1 a finding, 2 configuration or schema error, 3 unreadable input, 4 internal error.

A policy file (`--policy`) can disable or require rules, change a rule's severity, add task types and give a world size formula such as `node_count * processes_per_node + 1`. Schemas for the job specification, `TF_CONFIG`, the policy and the report are in [schemas](schemas).

## Cloud locations

`cargo build --release --features cloud_storage` adds `gs://`, `s3://` and `abfss://container@account.dfs.core.windows.net/path`, using the standard credential settings of each cloud.

| Platform | Read | Write | How it was tested |
|---|---|---|---|
| Local files | yes | yes | Linux |
| Amazon S3 | yes | yes | moto emulator only |
| Azure Blob Storage | yes | yes | Azurite emulator only |
| Google Cloud Storage | yes | not tested | fake-gcs-server emulator only |

No real cloud has been contacted. To run the emulator tests, start the three emulators locally, run `python3 scripts/prepare_emulators.py`, then set `EMULATOR_TESTS=1`, the usual dummy emulator settings, and run `cargo test --all-features`. `STORAGE_EMULATOR_HOST` is for local emulators only; never set it with real data.

## Limits

A strategy imported under another name is not recognized. Any `fit` call counts as distributing the dataset. SageMaker, Kubeflow and Ray job files are not read. PyTorch code rules, such as a missing distributed sampler, are not rebuilt here; see [torch-preflight](https://github.com/highwaterlabs/torch-preflight).

## The documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v1.txt) | what the tool is and is not, and the prior-art record |
| [Specification](docs/2_Specification_v2.txt) | the requirements and rules |
| [Pseudocode](docs/3_Pseudocode_v2.txt) | the algorithms in English Readable Code |
| [Architecture](docs/4_Architecture_v1.txt) | the Rust design |
| [Refinement](docs/5_Refinement_v2.txt) | the test plan and what testing found |
| [Completion](docs/6_Completion_v2.txt) | the honest status report |
| [Demonstration](docs/7_Demonstration_v2.txt) | how to show it |
| [Announcing paper](paper/distributed_training_config_checker_paper_v1.txt) | the scientific paper for version 0.1.0 |

The rules this repository follows are in [CONSTITUTION.md](CONSTITUTION.md). License: Apache-2.0, see [LICENSE](LICENSE).

---

<p align="center">Part of the <strong>AIU</strong> (Artificial Intelligence University) family of open standards and tools.</p>
