pub mod cpu;
pub mod nestest;
pub mod opcodes;
pub mod trace;

use std::process;

const ROM_PATH: &str = "test/nestest.nes";
const EXPECTED_LOG_PATH: &str = "test/nestest.log";
const OUTPUT_LOG_PATH: &str = "test/mytrace.log";

//how many lines of the trace to show before a mismatch
const CONTEXT_LINES: usize = 5;

//runs nestest.nes, compares the trace against nestest.log and prints the result.
//the full trace is written to test/mytrace.log so it can be diffed against the reference
fn main() {
    let rom = std::fs::read(ROM_PATH)
        .unwrap_or_else(|e| panic!("couldn't read {}: {}", ROM_PATH, e));
    let expected_log = std::fs::read_to_string(EXPECTED_LOG_PATH)
        .unwrap_or_else(|e| panic!("couldn't read {}: {}", EXPECTED_LOG_PATH, e));

    let report = nestest::run(&rom, &expected_log);

    match &report.mismatch {
        Some(m) => {
            println!("MISMATCH at line {} of {}", m.line_number, report.expected_lines);
            let before = &report.trace[..report.trace.len() - 1];
            let start = before.len().saturating_sub(CONTEXT_LINES);
            for (i, line) in before[start..].iter().enumerate() {
                println!("  {:>5}       {}", start + i + 1, line);
            }
            println!("  expected:   {}", m.expected);
            println!("  got:        {}", m.got);
        }
        None => println!(
            "all {} lines match {}",
            report.trace.len(),
            EXPECTED_LOG_PATH
        ),
    }

    println!(
        "result bytes: $02 = {:02X} (official), $03 = {:02X} (unofficial), 00 = pass",
        report.official_result, report.unofficial_result
    );

    let mut output = report.trace.join("\n");
    output.push('\n');
    match std::fs::write(OUTPUT_LOG_PATH, output) {
        Ok(()) => println!("full trace written to {}", OUTPUT_LOG_PATH),
        Err(e) => eprintln!("couldn't write {}: {}", OUTPUT_LOG_PATH, e),
    }

    if report.passed() {
        println!("nestest PASSED");
    } else {
        println!("nestest FAILED");
        process::exit(1);
    }
}
