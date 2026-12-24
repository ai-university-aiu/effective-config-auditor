// Import the comparison - Purpose: The compare command
use crate::comparison::{comparison_compare, Inputs};
// Import the error helpers - Purpose: Exit codes and the error object
use crate::error_model::{error_model_configuration, error_model_exit_code, error_model_internal, error_model_kind_name, Outcome, ToolError};
// Import the explanation - Purpose: The explain command
use crate::explanation::explanation_explain;
// Import the settings readers - Purpose: Rules files and configuration files
use crate::{settings::{settings_parse_key_map, settings_parse_policy, settings_parse_read_keys}, settings_file::settings_file_read};
// Import the storage trait - Purpose: All reading and writing
use crate::storage::Storage;
// Import the option parser - Purpose: Command line options
use clap::{error::ErrorKind as UsageKind, Args, Parser, Subcommand};
// Import the writer trait - Purpose: Output streams
use std::io::Write;

// Define the constant called CONFIGURATION_LIMIT - Purpose: Four mebibytes per configuration file
const CONFIGURATION_LIMIT: u64 = 4 << 20;

// Define the constant called LOG_LIMIT - Purpose: Sixty four mebibytes per log
const LOG_LIMIT: u64 = 64 << 20;

// Define the constant called RULES_LIMIT - Purpose: One mebibyte per rules file
const RULES_LIMIT: u64 = 1 << 20;

// Define the structure called Program - Purpose: The top of the command line
#[derive(Parser)]
// Configure the command line shape - Purpose: Name, help and nesting
#[command(name = "effective_config_auditor", version, about = "Name every setting where declared files, the resolved dump and the run log disagree.")]
// Define the type Program - Purpose: Hold related data under one name
struct Program {
    // Configure the command line shape - Purpose: Name, help and nesting
    #[command(subcommand)]
    // Field holding the chosen command - Purpose: compare or explain
    command: Command,
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Subcommand)]
// Define the enumeration called Command - Purpose: The two commands
enum Command {
    /// Compare the sources and report every key that disagrees
    // Declare Compare - Purpose: A field or variant named for what it holds
    Compare(Options),
    /// Show everything known about one key
    // Declare Explain - Purpose: A field or variant named for what it holds
    Explain {
        /// The dotted key, for example optimizer.learning_rate
        // Declare the command line option - Purpose: Its long name is given here
        #[arg(long)]
        // Declare key - Purpose: A field or variant named for what it holds
        key: String,
        // Configure the command line shape - Purpose: Name, help and nesting
        #[command(flatten)]
        // Field holding the shared options - Purpose: Same sources as compare
        options: Options,
    },
}

// Derive the standard abilities - Purpose: Printing, copying, comparing or reading as listed
#[derive(Args)]
// Define the structure called Options - Purpose: The sources and rules
struct Options {
    /// Declared configuration file; repeat for layers, later files override earlier ones
    // Declare the command line option - Purpose: Its long name is given here
    #[arg(long)]
    // Declare declared - Purpose: A field or variant named for what it holds
    declared: Vec<String>,
    /// The resolved dump written by the job or its framework
    // Declare the command line option - Purpose: Its long name is given here
    #[arg(long)]
    // Declare resolved - Purpose: A field or variant named for what it holds
    resolved: Option<String>,
    /// The run log
    // Declare the command line option - Purpose: Its long name is given here
    #[arg(long)]
    // Declare log - Purpose: A field or variant named for what it holds
    log: Option<String>,
    /// JSON file of key to log pattern
    // Declare the command line option - Purpose: Its long name is given here
    #[arg(long = "key_map")]
    // Declare key_map - Purpose: A field or variant named for what it holds
    key_map: Option<String>,
    /// JSON policy file
    // Declare the command line option - Purpose: Its long name is given here
    #[arg(long)]
    // Declare policy - Purpose: A field or variant named for what it holds
    policy: Option<String>,
    /// JSON list of the keys the job says it read
    // Declare the command line option - Purpose: Its long name is given here
    #[arg(long = "read_keys")]
    // Declare read_keys - Purpose: A field or variant named for what it holds
    read_keys: Option<String>,
    /// Where to write the report instead of standard output
    // Declare the command line option - Purpose: Its long name is given here
    #[arg(long)]
    // Declare output - Purpose: A field or variant named for what it holds
    output: Option<String>,
}

// Define a function called command_line_check with the options and whether this is compare - Purpose: Refuse wrong combinations before anything is read
fn command_line_check(options: &Options, comparing: bool) -> Outcome<()> {
    // Count the sources - Purpose: Comparing needs two
    let sources = usize::from(!options.declared.is_empty()) + usize::from(options.resolved.is_some()) + usize::from(options.log.is_some());
    // Refuse too few sources - Purpose: One source cannot disagree
    if sources < if comparing { 2 } else { 1 } { return Err(error_model_configuration("compare needs two of --declared, --resolved and --log; explain needs one")); }
    // Require patterns to compare a log - Purpose: Values cannot be read without them
    if comparing && options.log.is_some() && options.key_map.is_none() { return Err(error_model_configuration("--log needs --key_map")); }
    // Refuse patterns without a log - Purpose: They would be silently unused
    if options.key_map.is_some() && options.log.is_none() { return Err(error_model_configuration("--key_map needs --log")); }
    // Require declared files for the read list - Purpose: It applies to declared keys
    if options.read_keys.is_some() && options.declared.is_empty() { return Err(error_model_configuration("--read_keys needs --declared")); }
    // Refuse writing over an input - Purpose: The tool never changes a configuration
    let inputs = options.declared.iter().chain([&options.resolved, &options.log, &options.key_map, &options.policy, &options.read_keys].into_iter().flatten());
    // Compare each input name with the output name - Purpose: A leading dot slash is the same file
    if options.output.as_ref().is_some_and(|output| inputs.into_iter().any(|input| input.trim_start_matches("./") == output.trim_start_matches("./"))) { return Err(error_model_configuration("--output must not be one of the inputs")); }
    // The options are usable - Purpose: Continue
    Ok(())
}

// Define a function called command_line_load with the options and storage - Purpose: Read the rules first and then the sources
fn command_line_load(options: &Options, storage: &dyn Storage) -> Outcome<Inputs> {
    // Read the policy or use the defaults - Purpose: Defaults are an empty policy
    let policy = match &options.policy { Some(location) => settings_parse_policy(&storage.storage_read(location, RULES_LIMIT)?)?, None => settings_parse_policy(b"{}")? };
    // Read the key map - Purpose: Optional
    let key_map = match &options.key_map { Some(location) => Some(settings_parse_key_map(&storage.storage_read(location, RULES_LIMIT)?)?), None => None };
    // Read the read keys - Purpose: Optional
    let read_keys = match &options.read_keys { Some(location) => Some(settings_parse_read_keys(&storage.storage_read(location, RULES_LIMIT)?)?), None => None };
    // Read each declared file - Purpose: In order
    let declared = options.declared.iter().map(|location| Ok((location.clone(), settings_file_read(location, &storage.storage_read(location, CONFIGURATION_LIMIT)?)?))).collect::<Outcome<Vec<_>>>()?;
    // Read the resolved dump - Purpose: Optional
    let resolved = match &options.resolved { Some(location) => Some((location.clone(), settings_file_read(location, &storage.storage_read(location, CONFIGURATION_LIMIT)?)?)), None => None };
    // Read the log - Purpose: Stray bytes are replaced, because logs often hold them
    let log = match &options.log { Some(location) => Some((location.clone(), String::from_utf8_lossy(&storage.storage_read(location, LOG_LIMIT)?).into_owned())), None => None };
    // Return everything - Purpose: Ready to compare
    Ok(Inputs { declared, resolved, log, key_map, policy, read_keys })
}

// Define a function called command_line_emit with a document, an output choice, storage and a stream - Purpose: Write the report
fn command_line_emit<T: serde::Serialize>(document: &T, target: &Option<String>, storage: &dyn Storage, output: &mut dyn Write) -> Outcome<()> {
    // Write pretty JSON with a final line break - Purpose: Readable and stable
    let text = serde_json::to_string_pretty(document).map_err(|_| error_model_internal("the report could not be written as JSON"))? + "\n";
    // Choose the destination - Purpose: A location or the output stream
    match target { Some(location) => storage.storage_write(location, text.as_bytes()), None => output.write_all(text.as_bytes()).map_err(|_| error_model_internal("standard output could not be written")) }
}

// Define a function called command_line_run with a command, storage and a stream - Purpose: Do the work and give the exit code
fn command_line_run(command: Command, storage: &dyn Storage, output: &mut dyn Write) -> Outcome<i32> {
    // Choose the command - Purpose: The two share loading
    let verdict = match command {
        // Compare - Purpose: The full report
        Command::Compare(options) => {
            // Check the options - Purpose: Fail early
            command_line_check(&options, true)?;
            // Compare - Purpose: Apply the rules
            let report = comparison_compare(&command_line_load(&options, storage)?)?;
            // Write it - Purpose: Deliver
            command_line_emit(&report, &options.output, storage, output)?;
            // Keep the verdict - Purpose: Chooses the exit code
            report.verdict
        }
        // Explain - Purpose: One key
        Command::Explain { key, options } => {
            // Check the options - Purpose: Fail early
            command_line_check(&options, false)?;
            // Explain - Purpose: Gather the view
            let view = explanation_explain(&command_line_load(&options, storage)?, &key)?;
            // Write it - Purpose: Deliver
            command_line_emit(&view, &options.output, storage, output)?;
            // Keep the verdict - Purpose: Chooses the exit code
            view.verdict
        }
    };
    // Zero for agreement and one for disagreement - Purpose: The exit code contract
    Ok(if verdict == "agree" { 0 } else { 1 })
}

// Define a function called command_line_report_error with an error and a stream - Purpose: Write the error object
pub fn command_line_report_error(error: &ToolError, errors: &mut dyn Write) -> i32 {
    // Find the exit code - Purpose: By kind
    let code = error_model_exit_code(error.kind);
    // Write one JSON object - Purpose: Programs can read it; a failed write leaves only the exit code
    let _ = writeln!(errors, "{}", serde_json::json!({"error_kind": error_model_kind_name(error.kind), "exit_code": code, "message": error.message}));
    // Return the code - Purpose: The caller exits with it
    code
}

// Define a function called command_line_execute with arguments, storage and the two streams - Purpose: The single door used by the program and the tests
pub fn command_line_execute(arguments: &[String], storage: &dyn Storage, output: &mut dyn Write, errors: &mut dyn Write) -> i32 {
    // Parse the options - Purpose: Help and version are not failures
    let program = match Program::try_parse_from(arguments) {
        // The options are well formed - Purpose: Continue
        Ok(program) => program,
        // Help or version was asked for - Purpose: Print it and succeed
        Err(usage) if matches!(usage.kind(), UsageKind::DisplayHelp | UsageKind::DisplayVersion) => return if write!(output, "{}", usage.render()).is_ok() { 0 } else { 4 },
        // Anything else is a configuration error - Purpose: Exit code two
        Err(usage) => return command_line_report_error(&error_model_configuration(usage.render().to_string().trim()), errors),
    };
    // Run and turn any failure into its code - Purpose: One exit path
    command_line_run(program.command, storage, output).unwrap_or_else(|error| command_line_report_error(&error, errors))
}
