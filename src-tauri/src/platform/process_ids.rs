//! Which processes exist, without asking anything about them.

/// The ids of all processes, or `None` when the OS doesn't say.
#[cfg(target_os = "macos")]
pub fn process_ids() -> Option<Vec<u32>> {
    // SAFETY: Without a buffer this only returns how many processes there are.
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    // Some more, for those that start in between.
    let mut ids: Vec<libc::pid_t> = vec![0; usize::try_from(count).ok()? + 64];
    let size = libc::c_int::try_from(std::mem::size_of_val(ids.as_slice())).ok()?;
    // SAFETY: The kernel writes at most `size` bytes, which is how big the buffer is.
    let count = unsafe { libc::proc_listallpids(ids.as_mut_ptr().cast(), size) };
    ids.truncate(usize::try_from(count).ok().filter(|count| *count > 0)?);
    Some(ids.into_iter().map(libc::pid_t::unsigned_abs).collect())
}

/// The ids of all processes, or `None` when the OS doesn't say.
#[cfg(not(target_os = "macos"))]
pub fn process_ids() -> Option<Vec<u32>> {
    let entries = std::fs::read_dir("/proc").ok()?;
    Some(
        entries
            .flatten()
            .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
            .collect(),
    )
}

#[cfg(all(test, unix))]
mod tests {
    use super::process_ids;

    #[test]
    fn this_process_and_its_parent_are_listed() {
        let ids = process_ids().unwrap();
        assert!(ids.contains(&std::process::id()));
        assert!(ids.contains(&std::os::unix::process::parent_id()));
    }
}
