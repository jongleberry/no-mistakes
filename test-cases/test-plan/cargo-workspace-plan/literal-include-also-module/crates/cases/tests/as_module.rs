#[path = "cases/shared.rs"]
mod shared;

#[test]
fn loads_shared_module() {
    let _ = std::any::type_name::<fn()>();
}
