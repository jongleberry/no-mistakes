//! Recognized `docker build` option arities.

pub(super) fn build_bool(name: &str) -> bool {
    matches!(
        name,
        "check"
            | "disable-content-trust"
            | "force-rm"
            | "help"
            | "no-cache"
            | "no-hints"
            | "provenance"
            | "pull"
            | "push"
            | "quiet"
            | "rm"
            | "sbom"
            | "squash"
    )
}

pub(super) fn build_value(name: &str) -> bool {
    matches!(
        name,
        "add-host"
            | "allow"
            | "annotation"
            | "attest"
            | "build-arg"
            | "build-context"
            | "cache-from"
            | "cache-to"
            | "call"
            | "cgroup-parent"
            | "cpu-period"
            | "cpu-quota"
            | "cpu-shares"
            | "cpuset-cpus"
            | "cpuset-mems"
            | "file"
            | "iidfile"
            | "label"
            | "memory"
            | "memory-swap"
            | "metadata-file"
            | "network"
            | "output"
            | "platform"
            | "progress"
            | "secret"
            | "shm-size"
            | "ssh"
            | "tag"
            | "target"
            | "ulimit"
    )
}
