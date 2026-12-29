// Stand-in for the real binary in installer and npm tests: prints the version
// and exits with the code given as `--exit N`.
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--exit") {
        std::process::exit(args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0));
    }
    if std::env::var_os("FAKE_LOCKPICK_WARN").is_some() {
        eprintln!("warning: something harmless");
    }
    println!("lockpick 0.1.0");
    if !args.is_empty() && args[0] != "--version" {
        println!("args: {}", args.join(" "));
    }
}
