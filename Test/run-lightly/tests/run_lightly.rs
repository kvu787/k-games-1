// Each run makes a job of its own, though these tests may run in one.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const RUN_LIGHTLY: &str = concat!(env!("CARGO_MANIFEST_DIR"), r"\..\..\Program\RunLightly\RunLightly.ps1");
const PRINT_ARGUMENTS: &str = env!("CARGO_BIN_EXE_print-arguments");

// Without the colors that pwsh adds in some terminals.
fn pwsh() -> Command {
    let mut command = Command::new("pwsh");
    command.env("NO_COLOR", "1");
    command
}

fn run_lightly() -> Command {
    let mut command = pwsh();
    command.args(["-NoProfile", "-NonInteractive", "-File", RUN_LIGHTLY]).env_remove("KGAMES_LIGHT_JOB");
    command
}

fn powershell(script: &str, in_a_job_already: bool) -> Command {
    let mut command = pwsh();
    command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    if in_a_job_already {
        command.env("KGAMES_LIGHT_JOB", "unused");
    } else {
        command.env_remove("KGAMES_LIGHT_JOB");
    }
    command
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

// The lines before and after one that's ---.
fn halves(output: &Output) -> (Vec<String>, Vec<String>) {
    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{printed}{}", String::from_utf8_lossy(&output.stderr));
    let lines: Vec<String> = printed.lines().map(str::to_string).collect();
    let middle = lines.iter().position(|line| line == "---").expect(&printed);
    (lines[..middle].to_vec(), lines[middle + 1..].to_vec())
}

// Arguments that PowerShell reads in ways of its own.
const ARGUMENTS: &str = r#"-p x -getProperty:Foo -oC:\out '-q:a' -n:5 -f:a,b '--' --flag /p:X=1 '' 'a b' 'say "hi"' x,y --format=%h,%s @{a=1} $null"#;

fn printed_arguments() -> Vec<String> {
    [
        "-p", "x", "-getProperty:Foo", r"-oC:\out", "-q:a", "-n:5", "-f:a,b", "--", "--flag", "/p:X=1", "", "a b",
        r#"say "hi""#, "x,y", "--format=%h,%s", "System.Collections.Hashtable",
    ]
    .iter()
    .map(|argument| format!("{argument:?}"))
    .collect()
}

#[test]
fn a_program_gets_its_arguments_as_from_powershell() {
    for in_a_job_already in [false, true] {
        let program = quote(PRINT_ARGUMENTS);
        let script = format!("& {program} {ARGUMENTS}; '---'; & {} {program} {ARGUMENTS}; exit $LASTEXITCODE", quote(RUN_LIGHTLY));
        let (directly, through_run_lightly) = halves(&powershell(&script, in_a_job_already).output().unwrap());
        assert_eq!(directly, printed_arguments());
        assert_eq!(through_run_lightly, printed_arguments(), "in a job already: {in_a_job_already}");
    }
}

#[test]
fn a_script_gets_its_parameters_as_from_powershell() {
    let script = Path::new(env!("CARGO_TARGET_TMPDIR")).join("run-lightly-parameters.ps1");
    std::fs::write(
        &script,
        "param([string]$Name, [int]$Count, [switch]$Loud)\r\n\
         Set-StrictMode -Version Latest\r\n\
         $ErrorActionPreference = 'Stop'\r\n\
         \"Name $Name, count $Count, loud $Loud\"\r\n\
         foreach ($argument in $args) { \"And $argument\" }\r\n\
         exit 7\r\n",
    )
    .unwrap();
    let script = quote(script.to_str().unwrap());
    let arguments = "-Name foo -Count 3 -Loud extra 'a b'";
    let expected = ["Name foo, count 3, loud True", "And extra", "And a b", "Exit code 7"];
    for in_a_job_already in [false, true] {
        let run = format!(
            "& {script} {arguments}; \"Exit code $LASTEXITCODE\"; '---'; & {} {script} {arguments}; \"Exit code $LASTEXITCODE\"",
            quote(RUN_LIGHTLY)
        );
        let (directly, through_run_lightly) = halves(&powershell(&run, in_a_job_already).output().unwrap());
        assert_eq!(directly, expected);
        assert_eq!(through_run_lightly, expected, "in a job already: {in_a_job_already}");
    }
}

// The time is long, as RunLightly runs at idle priority.
fn output_within(mut command: Command, time: Duration) -> Output {
    let child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || sender.send(child.wait_with_output()));
    match receiver.recv_timeout(time) {
        Ok(output) => output.unwrap(),
        Err(_) => panic!("{command:?}'s output didn't end within {time:?}: something holds it open"),
    }
}

#[test]
fn the_exit_code_comes_back_whole_and_a_crash_is_said_in_full() {
    for (code, said) in [(0, None), (3, None), (-1073741819, Some("RunLightly: the command exited with 0xC0000005"))] {
        let output = run_lightly().arg(PRINT_ARGUMENTS).env("PRINT_ARGUMENTS_EXIT_CODE", code.to_string()).output().unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(code), "{errors}");
        match said {
            Some(said) => assert!(errors.contains(said), "{errors}"),
            None => assert!(!errors.contains("RunLightly:"), "{errors}"),
        }
    }
}

#[test]
fn run_in_background_through_run_lightly_says_to_run_it_directly() {
    let run_in_background = concat!(env!("CARGO_MANIFEST_DIR"), r"\..\..\Program\RunInBackground\RunInBackground.ps1");
    let mut command = run_lightly();
    command.args([run_in_background, "game-input-demo"]);
    let output = output_within(command, Duration::from_secs(300));
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{errors}");
    // PowerShell wraps an error's message in lines that start with |.
    let words = errors.split_whitespace().filter(|word| *word != "|").collect::<Vec<_>>().join(" ");
    assert!(words.contains(r"run Program\RunInBackground\RunInBackground.ps1 directly, not through RunLightly"), "{errors}");
    assert!(output.stdout.is_empty(), "{}", String::from_utf8_lossy(&output.stdout));
}

fn store_alias(name: &str) -> PathBuf {
    let alias = Path::new(&std::env::var("LOCALAPPDATA").unwrap()).join(r"Microsoft\WindowsApps").join(name);
    assert!(alias.exists(), "Windows 11 has {}", alias.display());
    alias
}

// winget's alias, which every Windows 11 has, starts winget in a job of its own.
#[test]
fn a_command_that_cant_join_the_job_is_ended_and_said_why() {
    let mut command = run_lightly();
    command.arg(store_alias("winget.exe")).arg("--version");
    let output = output_within(command, Duration::from_secs(300));
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{errors}");
    assert!(errors.contains("didn't let the command's process join RunLightly's job"), "{errors}");
    assert!(output.stdout.is_empty(), "{}", String::from_utf8_lossy(&output.stdout));
}
