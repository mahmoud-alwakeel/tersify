use clap::Parser;
use std::io;

fn main() {
    let args = tersify::Args::parse();

    if let Err(e) = tersify::run(args) {
        // `tersify big.log | head` closes the pipe early. That's normal, not an error.
        let broken_pipe = e
            .downcast_ref::<io::Error>()
            .is_some_and(|err| err.kind() == io::ErrorKind::BrokenPipe);
        if broken_pipe {
            std::process::exit(0);
        }

        eprintln!("tersify: {e}");
        std::process::exit(1);
    }
}
