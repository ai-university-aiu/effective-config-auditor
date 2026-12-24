<h1 align="center">Effective Config Auditor</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache-2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Compares declared configuration files, the resolved dump, and the values seen in the run log, and names every setting that disagrees.</strong></p>

---

## The problem

A file says `learning_rate: 0.01`, someone passes `0.1` on the command line, and the run log records the file value. Later nobody can tell which value produced the model.

## What it does

`effective_config_auditor` flattens three kinds of input into dotted keys (for example `optimizer.learning_rate`) and reports every key where they disagree, with file and line:

- **declared** - your YAML, JSON, or TOML files (repeat `--declared`; later files override earlier ones)
- **resolved** - the final settings your job or framework writes out
- **observed** - values pulled from the run log by patterns you supply

It never claims agreement it did not see: a mapped key that no log line matches is reported as `unobserved`, which fails by default.

## Build and use

```
cargo build --release
cd conformance

../target/release/effective_config_auditor compare --declared inputs/config.yaml --resolved inputs/resolved.json --log inputs/run.log --key_map inputs/key_map.json
../target/release/effective_config_auditor compare --declared inputs/config.yaml --resolved inputs/resolved.json --policy inputs/policy.json
../target/release/effective_config_auditor explain --key optimizer.learning_rate --declared inputs/config.yaml --log inputs/run.log
```

Exit codes: `0` agree, `1` disagreement, `2` configuration or schema error, `3` unreadable input, `4` internal error. Errors are one JSON object on standard error. Output is JSON.

### Key map

Each pattern is a regular expression with exactly one capture group around the value.

```json
{
  "schema_version": "1",
  "keys": { "optimizer.learning_rate": "learning_rate=([0-9.eE+-]+)" },
  "run_identifier": { "key": "run_name", "pattern": "run=(\\S+)" }
}
```

### Policy (all fields optional)

```json
{
  "schema_version": "1",
  "ignore_keys": ["logging.*"],
  "allowed_overrides": ["optimizer.learning_rate"],
  "mask_keys": ["owner"],
  "mask_secrets": true,
  "unobserved": "finding",
  "resolved_only": "note",
  "log_occurrence": "all"
}
```

An allowed override excuses only the difference between declared and resolved. The log is still checked against the resolved value.

### Read keys

`--read_keys keys.json` takes a JSON list of the keys your job says it read. A declared key that is not listed (and has no listed parent) is reported as `declared_never_read`. The tool cannot find this out by itself.

## Limits

- Log parsing is the weak point. A loose pattern can capture the wrong text, so every observed value is shown with its line.
- YAML merge keys and tags are refused, as are repeated keys and a second YAML document.
- A plain YAML `010` is read as ten; some older loaders read eight.
- Secret masking is by key name (`password`, `secret`, `token`, `credential`, `api_key` and similar). A secret stored under an ordinary name, or inside a web address, is shown unless you add it to `mask_keys`.
- `--output` is refused when it names an input exactly; other spellings of the same file are not detected.
- If all you need is a diff of two files, a diff tool is enough.

## Cloud storage (optional, emulators only so far)

`cargo build --release --features cloud_storage` adds `gs://`, `s3://`, and `abfss://` locations. The default build contains no cloud code.

| Platform | Read | Write | Tested against |
|---|---|---|---|
| Local files | tested | tested | Linux |
| Amazon S3 | tested | tested | moto emulator only |
| Azure Blob | tested | tested | Azurite emulator only |
| Google Cloud Storage | tested | **untested** | fake-gcs-server emulator only |

No real cloud was ever contacted. Each platform uses its standard credential variables. `STORAGE_EMULATOR_HOST` is for local test emulators only, because it switches real credentials off.

## Tests

`cargo test` runs 36 tests and all pass; `cargo test --all-features` runs 42 and all pass (3 are emulator tests that skip unless `EMULATOR_TESTS=1`; with the emulators running all 42 passed). `cargo clippy --all-targets --all-features` reports no warnings. Measured on one Linux machine; macOS and Windows are untested.

## Documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v1.txt) | what it is, what it is not, and the prior-art record |
| [Specification](docs/2_Specification_v2.txt) | requirements and limits |
| [Pseudocode](docs/3_Pseudocode_v2.txt) | the algorithms in English Readable Code |
| [Architecture](docs/4_Architecture_v2.txt) | modules and adapters |
| [Refinement](docs/5_Refinement_v2.txt) | test plan, risks, defects found and repaired |
| [Completion](docs/6_Completion_v2.txt) | the honest status report |
| [Demonstration](docs/7_Demonstration_v2.txt) | how to show it |
| [Paper](paper/effective_config_auditor_paper_v1.txt) | the announcing paper |

The repository follows [CONSTITUTION.md](CONSTITUTION.md).

## License

Apache-2.0. See [LICENSE](LICENSE).
