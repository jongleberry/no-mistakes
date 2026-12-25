use super::model::{
    ArgExpr, BindingConstruct, CallSite, CallTarget, CallableKey, ClassField, ConstructSite,
    FieldWrite, FileId, FileProjection, PoolId, ProjectProjection,
};
use super::options::{compile_options, Options};
use super::pool_use::Reach;
use super::pools::PoolResolver;
use super::tests::test_local as local;

const FILE: FileId = FileId(0);
/// `helper` reads the fields at 110, and writes `late` before that.
const HELPER: u32 = 100;

fn pool_at(construct_offset: u32) -> PoolId {
    PoolId {
        file: FILE,
        construct_offset,
    }
}

fn construct(offset: u32) -> ConstructSite {
    ConstructSite {
        offset,
        specifier: "pg".to_owned(),
        export_path: "Pool".to_owned(),
        target_file: None,
    }
}

fn field(name: &str, own: Option<u32>) -> ClassField {
    ClassField {
        class: 1,
        name: name.to_owned(),
        type_name: None,
        construct: own.map(construct),
        value: own.is_none().then(|| local(0, "pool")),
    }
}

fn write(name: &str, offset: u32, until: u32) -> FieldWrite {
    FieldWrite {
        class: 1,
        name: name.to_owned(),
        offset,
        until,
    }
}

/// `shared` is the module pool at 10. `own` is the pool at 20, and `late` the one at 30.
fn project() -> ProjectProjection {
    let file = FileProjection {
        path: "src/repo.ts".to_owned(),
        binding_constructs: vec![BindingConstruct {
            scope: 0,
            name: "pool".to_owned(),
            construct: construct(10),
        }],
        class_fields: vec![
            field("shared", None),
            field("own", Some(20)),
            field("late", Some(30)),
        ],
        field_writes: vec![write("late", 105, 190), write("own", 250, 290)],
        ..Default::default()
    };
    ProjectProjection { files: vec![file] }
}

/// The pool that a caller at `at` knows after `source_callee()` read `name` at `read`.
fn known(source_callee: &str, name: &str, read: u32, at: u32) -> Option<PoolId> {
    let project = project();
    let options = compile_options(&Options::default()).unwrap();
    let pools = PoolResolver::build(&project, &options);
    let callee = CallableKey {
        file: FILE,
        callable_id: HELPER,
    };
    let (object, method) = source_callee.split_once('.').unwrap();
    let site = CallSite {
        caller_id: Some(200),
        line: 1,
        offset: at,
        end: at + 10,
        awaited: true,
        callback_join: false,
        source_callee: source_callee.to_owned(),
        callee_expr: ArgExpr::Member(Box::new(local(0, object)), method.to_owned()),
        arguments: vec![],
        bound_count: 0,
        spread_at: None,
        target: CallTarget::Unknown,
    };
    let expr = ArgExpr::Field {
        class: 1,
        name: name.to_owned(),
        at: read,
    };
    let pool = pools.held_pool(FILE, None, &expr).unwrap();
    let used = pools.pool_use(FILE, &expr, pool);
    Some(pools.reached(Reach::call(FILE, callee, &site), used)?.pool)
}

#[test]
fn a_caller_knows_a_field_as_what_it_holds_at_the_call() {
    for (source_callee, name, read, at, want) in [
        ("this.count", "shared", 110, 210, Some(pool_at(10))),
        ("this.count", "own", 110, 210, Some(pool_at(20))),
        // The caller wrote the field before the call, up to 250.
        ("this.count", "own", 110, 260, Some(pool_at(250))),
        // That write ends with its method.
        ("this.count", "own", 110, 300, Some(pool_at(20))),
        // The callee wrote the field before it read it.
        ("this.count", "late", 110, 210, None),
        // A `const` outside the callee read the field earlier.
        ("this.count", "own", 90, 260, Some(pool_at(20))),
        // Another instance shares only the module pool.
        ("other.count", "shared", 110, 260, Some(pool_at(10))),
        ("other.count", "own", 110, 210, None),
        ("this.other.count", "own", 110, 210, None),
    ] {
        assert_eq!(
            known(source_callee, name, read, at),
            want,
            "{source_callee} {name} {read} {at}"
        );
    }
}
