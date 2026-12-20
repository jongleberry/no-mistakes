use super::collect;

#[test]
fn go_subtests_and_nested_subtests_are_collected_and_loops_ignored() {
    let source = r#"
package p
import "testing"

func TestSuite(t *testing.T) {
    t.Run("a", func(t *testing.T) {
        x := 1
        _ = x
    })
    t.Run("b", func(sub *testing.T) {
        sub.Run("inner", func(t *testing.T) {
            y := 2
            _ = y
        })
    })
    for _, name := range []string{"x"} {
        t.Run(name, func(t *testing.T) {
            z := 3
            _ = z
        })
    }
}
"#;
    let bodies = collect(source).expect("valid Go");
    let titles: Vec<_> = bodies.iter().filter_map(|b| b.title.as_deref()).collect();
    assert!(titles.contains(&"TestSuite"));
    assert!(titles.contains(&"a"));
    assert!(titles.contains(&"b"));
    assert!(titles.contains(&"inner"));
    assert!(!titles.contains(&"name"));
}

#[test]
fn go_invalid_syntax_returns_error() {
    assert!(collect("package p\nfunc TestBad( {").is_err());
}
