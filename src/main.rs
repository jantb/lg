#[cfg(feature = "private-release")]
mod update;

#[cfg(not(feature = "private-release"))]
mod update {
    pub const VERSION: &str = env!("CARGO_PKG_VERSION");

    pub fn start() -> Option<std::sync::mpsc::Receiver<lg::app::Notice>> {
        None
    }

    pub fn check(_: bool) -> anyhow::Result<()> {
        anyhow::bail!("This lg build has no private update link")
    }
}

#[cfg(feature = "private-release")]
#[used]
static RELEASE: &str = concat!("melt-lg-release=", env!("LG_RELEASE_VERSION"));

#[cfg(feature = "private-release")]
#[used]
static RELEASE_SIGNATURE: [u8; lg::release::SLOT_LEN] = lg::release::empty_slot();

const USAGE: &str = "\
lg — a terminal UI for git

Usage:
  lg              Start the interactive TUI in the current repository
  lg config ...   Show, edit, export or import scoped configuration
  lg sandbox ...  Run the bundled Terrarium sandbox tools
  lg update       Check for and install a newer release
  lg --help       Show this message
  lg --version    Show the version
";

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => {
            let mut app = lg::app::App::new()?;
            app.notices = update::start();
            app.run()
        }
        Some("update") => update::check(true),
        Some("config") => lg::preferences_cli::run(&args[1..]),
        Some("sandbox") => terrarium::run_cli(
            std::iter::once(std::ffi::OsString::from("lg sandbox"))
                .chain(std::env::args_os().skip(2)),
        ),
        Some("-h" | "--help" | "help") => {
            print!("{USAGE}");
            Ok(())
        }
        Some("-V" | "--version" | "version") => {
            #[cfg(feature = "private-release")]
            std::hint::black_box(RELEASE);
            println!("lg {}", update::VERSION);
            Ok(())
        }
        Some(other) => {
            // Silently ignoring an argument makes a typo look like it worked.
            eprint!("lg: unrecognized argument '{other}'\n\n{USAGE}");
            std::process::exit(2);
        }
    }
}
