extern crate self as subject;

#[cfg(test)]
mod tests {
    #[test]
    fn local_import_shadows_library_name() {
        use std::time;
        {
            let _ = time::UNIX_EPOCH;
        }
    }

    #[test]
    fn local_import_shadows_root_alias() {
        use std::time as subject;
        {
            let _ = subject::UNIX_EPOCH;
        }
    }
}
