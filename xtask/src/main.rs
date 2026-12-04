use std::process::Command;

fn main() {
    let task = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "check".to_string());
    match task.as_str() {
        "check" => check(),
        "release" => {
            eprintln!("release: not implemented until sprint 8");
            std::process::exit(1);
        }
        other => {
            eprintln!("unknown task: {other}; usage: cargo xtask check|release");
            std::process::exit(2);
        }
    }
}

fn check() {
    run("cargo", &["fmt", "--all", "--", "--check"]);
    run(
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    );
    run("cargo", &["test", "--workspace"]);
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    run_in(npm, &["run", "build"], "gui");
    println!("xtask check: all steps passed");
}

fn run(program: &str, args: &[&str]) {
    run_in(program, args, ".");
}

fn run_in(program: &str, args: &[&str], dir: &str) {
    println!("> {program} {} (in {dir})", args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap_or_else(|e| panic!("failed to spawn {program}: {e}"));
    if !status.success() {
        eprintln!("step failed: {program} {}", args.join(" "));
        std::process::exit(status.code().unwrap_or(1));
    }
}
