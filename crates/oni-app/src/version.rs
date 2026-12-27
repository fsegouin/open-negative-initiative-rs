//! The version this copy says it is, in Settings and to the sites it is asked to reach.

/// The release stamps it, else the crate's.
pub fn version() -> &'static str {
    option_env!("ONI_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// What every request names itself: the app and its version alone, nothing of the computer.
pub fn user_agent() -> String {
    format!("OpenNegative/{} Sparkle-compatible", version())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_names_the_app_and_nothing_of_the_computer() {
        assert_eq!(user_agent(), format!("OpenNegative/{} Sparkle-compatible", version()));
        // Twin: the version is in it, so the reading would see a computer named beside it.
        assert!(user_agent().starts_with(&format!("OpenNegative/{} ", version())));
        assert!(!user_agent().contains("Mac") && !user_agent().contains(std::env::consts::OS));
    }
}
