//! The names of the user units LocalDeck starts projects in.

/// Every unit of `project` begins with this; a number and `.service` follow. The same for a project
/// on every start, so its units are found again after LocalDeck was closed.
pub fn unit_prefix(project: &str) -> String {
    // FNV-1a: a hash that stays the same from version to version.
    let hash = project
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("localdeck-{hash:016x}-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_projects_units_never_changes() {
        assert_eq!(unit_prefix("dir:/srv/web"), unit_prefix("dir:/srv/web"));
        assert_ne!(unit_prefix("dir:/srv/web"), unit_prefix("dir:/srv/web2"));
        assert_eq!(unit_prefix(""), "localdeck-cbf29ce484222325-");
    }
}
