//! Whether this run gets the GTK window or the egui chrome.
//!
//! A build with only `linux-gtk` always runs GTK. A build that also has
//! `chrome` (a development build, or one made to compare the two) runs GTK
//! unless asked otherwise: `--frontend=egui` on the command line, or
//! `HEION_FRONTEND=egui` in the environment.

/// The command-line switch, which GTK must not see.
pub const ARG_PREFIX: &str = "--frontend=";

pub fn gtk() -> bool {
    let from_args = std::env::args()
        .skip(1)
        .take_while(|arg| arg != "--")
        .find_map(|arg| arg.strip_prefix(ARG_PREFIX).map(str::to_owned));
    let request = from_args.or_else(|| std::env::var("HEION_FRONTEND").ok());
    decide(request.as_deref(), cfg!(feature = "chrome"))
}

fn decide(request: Option<&str>, chrome_built: bool) -> bool {
    let wants_egui = request.is_some_and(|request| {
        matches!(
            request.trim().to_ascii_lowercase().as_str(),
            "egui" | "chrome"
        )
    });
    !(wants_egui && chrome_built)
}

#[cfg(test)]
mod tests {
    use super::decide;

    #[test]
    fn gtk_unless_egui_is_asked_for_and_built() {
        assert!(decide(None, true));
        assert!(decide(Some("gtk"), true));
        assert!(!decide(Some("egui"), true));
        assert!(!decide(Some("Chrome"), true));
        assert!(decide(Some("egui"), false));
    }
}
