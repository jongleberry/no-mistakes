use std::path::PathBuf;
use std::process::Command;

#[cfg(all(unix, test))]
mod extra_cases {
    use super::*;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf()
    }

    #[test]
    fn covers_provenance_sinks_and_commands() {
        let mut p: PathBuf = repo_root();
        p.push("fixtures");
        let _ = std::fs::read_dir(&p);

        let mut q = PathBuf::new();
        q = std::env::current_dir().unwrap();
        let _ = WalkDir::new(&[q]);

        let live_concat = concat!(env!("CARGO_MANIFEST_DIR"), "/crates");
        let _ = WalkBuilder::new((&live_concat,));

        let safe_concat = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/data");
        let _ = glob::glob(safe_concat);
        let _ = glob::glob(Opts { root: repo_root() });
        let escaped = repo_root().join("fixtures/..");
        let _ = WalkDir::new(&escaped);
        assert!(std::fs::read_dir(repo_root()).is_ok());

        let svc = Svc;
        svc.analyze_method(Some(repo_root()));
        generate_impacted_checks(vec![repo_root()]);
        generate_impacted_checks({
            let inner = repo_root();
            inner
        });

        let _ = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(vec!["check"])
            .current_dir(repo_root())
            .output();
        let _ = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(repo_root())
            .args(["check", "--root", "."]);
        let _ = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(repo_root())
            .args(["check", "--root=."]);
        let _ = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(repo_root())
            .args(["check", "--root=./fixtures/sample/../.."]);
        let _ = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(repo_root())
            .args(["check", "--root"])
            .arg(&p);
        let _ = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(repo_root())
            .args(["check", "--root", "./fixtures/sample"]);
        let _ = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(repo_root())
            .args(["check", "--root=./fixtures/sample"]);
        let _ = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(repo_root())
            .args(["check", "--root", "/tmp/fixture"]);
    }

    struct WalkDir;
    impl WalkDir {
        fn new<T>(_: &T) {}
    }
    struct WalkBuilder;
    impl WalkBuilder {
        fn new<T>(_: T) {}
    }
    mod glob {
        pub fn glob<T>(_: T) {}
    }
    struct Opts {
        root: PathBuf,
    }
    struct Svc;
    impl Svc {
        fn analyze_method<T>(&self, _: T) {}
    }
    fn generate_impacted_checks<T>(_: T) {}
}

#[test]
fn escapes() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let _ = std::fs::read_dir(fixture.join(".."));
    let _ = std::fs::read_dir(fixture.parent().unwrap());
    let _ = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures", "/.."));
    let _ = std::fs::read_dir(fixture.join("nested").parent().unwrap());
    let _ = std::fs::read_dir(fixture.join("nested").join(".."));
}

#[test]
fn unknown_child() {
    let name = std::env::var("CASE").unwrap();
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let _ = std::fs::read_dir(fixture.join(&name));
}
