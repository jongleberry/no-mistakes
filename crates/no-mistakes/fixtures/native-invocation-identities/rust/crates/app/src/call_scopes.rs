use crate::safe_api;

mod concrete {
    pub struct Gauge;
    impl Gauge {
        pub fn create() {}
    }
}

pub fn nearer_glob<Gauge: Dispatch>() {
    {
        use crate::call_scopes::concrete::*;
        Gauge::create();
    }
    Gauge::create();
}

#[allow(non_camel_case_types)]
fn absolute_factory<parser>() -> ::parser::Lens {
    ::parser::Lens
}

pub fn absolute_result() {
    absolute_factory::<()>().read();
}

pub struct Service;

impl Service {
    pub fn run(&self) {}

    pub fn select<T>(&self) {}
    pub fn forward<Service: Dispatch>(&self, other: &Self) {
        self.run();
        Self::create();
        other.run();
        Self::create().run();
        Service::create();
    }
    pub fn create() -> Self {
        Service
    }
}

pub trait Dispatch {
    fn select<T>(&self) {}
    fn create() -> Self;

    fn forward(&self) {
        self.select::<u8>();
    }
}

pub fn concrete_receiver(value: &Service) {
    value.select::<u8>();
    Service::create();
}

pub fn generic_receiver<Service: Dispatch>(value: &Service) {
    value.select::<u8>();
    Service::create();
}

pub fn generic_factory<Service: Dispatch>() -> Service {
    Service::create()
}

pub fn outer<Service: Dispatch>() {
    mod inner {
        struct Service;
        impl Service {
            fn create() {}
        }
        pub fn call() {
            Service::create();
        }
    }
    Service::create();
}

pub fn local_module<Beacon: Dispatch>() {
    {
        #[allow(non_snake_case)]
        mod Beacon {
            pub fn create() {}
        }
        Beacon::create();
    }
    Beacon::create();
}

pub fn nearer_import<Service: Dispatch>(value: &Service) {
    use crate::call_scopes::Service;
    Service::create();
    value.select::<u8>();
}

pub fn generic_result<T: Dispatch>() {
    generic_factory::<T>().select::<u8>();
}

pub struct Other;

impl Other {
    pub fn run(&self) {}
}

pub fn make() -> Service {
    Service
}

pub fn helper_fn() -> bool {
    true
}

pub fn direct_call_return_shadowed_by_closure() {
    let make = || Other;
    make().run();
}

pub fn direct_call_return_unshadowed() {
    make().run();
}

pub fn direct_call_return_shadowed_by_param(make: fn() -> Other) {
    make().run();
}

pub fn direct_call_return_shadowed_by_local_fn() {
    fn make() -> Other {
        Other
    }
    make().run();
}

pub fn direct_call_return_shadowed_by_void_local_fn() {
    fn make() {}
    make().run();
}

pub fn direct_call_return_unrecognized_receiver() {
    (make)().run();
}

pub fn direct_call_return_shadowed_after_call() {
    make().run();
    let make = || Other;
    let _ = make;
}

pub fn bound_call_return_shadowed_before_let() {
    let make = || Other;
    let svc = make();
    svc.run();
}

pub fn bound_call_return_shadowed_after_let() {
    let svc = make();
    let make = || Other;
    let _ = make;
    svc.run();
}

pub fn bound_call_return_self_shadowing_init() {
    let make = make();
    make.run();
}

pub fn qualified_call_return_ignores_local_shadow() {
    let make = || Other;
    let _ = make;
    crate::call_scopes::make().run();
}

pub fn macro_let_init_same_name() {
    assert!({
        let helper_fn = helper_fn();
        helper_fn
    });
}

pub fn macro_let_shadows_later_call() {
    assert!({
        let helper_fn = || true;
        helper_fn()
    });
}

pub fn macro_let_init_then_shadowed_call() {
    assert!({
        let helper_fn: fn() -> bool = if helper_fn() { || true } else { || false };
        helper_fn()
    });
}

pub fn macro_matches_guard_let_init() {
    let _ = matches!(Some(true), Some(_) if {
        let helper_fn = helper_fn();
        helper_fn
    });
}

pub fn macro_call_return_bound_and_shadowed() {
    assert!({
        let svc = make();
        svc.run();
        let make = || Other;
        make().run();
        true
    });
}

pub fn macro_call_return_before_shadow() {
    assert!({
        make().run();
        let make = || Other;
        let _ = make;
        true
    });
}

pub fn macro_local_fn_decl() {
    assert!({
        fn local_in_macro() {
            safe_api::run();
        }
        local_in_macro();
        true
    });
}

pub fn macro_nested_let_init() {
    assert!({
        println!(
            "{:?}",
            {
                let helper_fn = helper_fn();
                helper_fn
            }
        );
        true
    });
}

trait Run {
    fn run(&self);
    fn create() -> Self;
}

trait Forward {
    fn relay(&self);
}

impl<Service: Run> Forward for Service {
    fn relay(&self) {
        self.run();
        Self::create();
    }
}

trait BorrowForward {
    fn relay_ref(&self);
}

impl<Service: Run> BorrowForward for &Service {
    fn relay_ref(&self) {
        self.run();
    }
}

impl Service {
    fn relay_concrete(&self) {
        self.run();
        Self::create();
    }
}
