pub fn host_fn() -> i32 {
    dep_alias::dep_val()
}

#[cfg(test)]
mod tests {
    std::include!("included_part.rs");
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/manifest_inc.rs"));
}
