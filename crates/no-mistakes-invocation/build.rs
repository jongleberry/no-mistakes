fn main() {
    println!("cargo::rustc-check-cfg=cfg(coverage)");
    println!("cargo::rustc-check-cfg=cfg(codspeed)");
    println!("cargo::rustc-check-cfg=cfg(nm_shard_all)");
    println!("cargo::rustc-check-cfg=cfg(nm_shard_0)");
    println!("cargo::rustc-check-cfg=cfg(nm_shard_1)");
    println!("cargo::rustc-check-cfg=cfg(nm_shard_2)");
    println!("cargo::rustc-check-cfg=cfg(nm_shard_postgres_source)");
    println!("cargo::rustc-check-cfg=cfg(nm_workspace_validation)");
    println!("cargo::rerun-if-env-changed=NO_MISTAKES_WORKSPACE_VALIDATION");
    println!("cargo::rerun-if-env-changed=NO_MISTAKES_LOCAL_SMOKE");
    if std::env::var("NO_MISTAKES_WORKSPACE_VALIDATION").as_deref() == Ok("1")
        && std::env::var("NO_MISTAKES_LOCAL_SMOKE").as_deref() != Ok("1")
    {
        println!("cargo::rustc-cfg=nm_workspace_validation");
    }
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-cfg=nm_shard_all");
}
