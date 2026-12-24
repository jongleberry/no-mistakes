#[cfg_attr(unix, path = "sys/unix.rs")]
#[cfg_attr(windows, path = "sys/windows.rs")]
mod imp;

fn main() {
    std::process::exit(imp::code());
}
