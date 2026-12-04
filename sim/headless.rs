fn main() {
    let args: Vec<_> = std::env::args().collect();
    if !anti_vs_sim::cli::dispatch(&args) {
        eprintln!(
            "Usage: anti_vs_headless --train | --control-league | --export-frames | --audit-replay headless JOURNAL.json"
        );
        std::process::exit(2);
    }
}
