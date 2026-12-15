use super::{csharp, declarations};

#[test]
fn csharp_collects_explicit_interface_qualifiers_for_indexers_and_operators() {
    let source = r#"interface IFirst { int this[int index] { get; } }
interface ISecond { int this[int index] { get; } }
interface IAddFirst<T> where T : IAddFirst<T> { static abstract T operator +(T left, T right); }
interface IAddSecond<T> where T : IAddSecond<T> { static abstract T operator +(T left, T right); }
interface IConvertFirst<T> where T : IConvertFirst<T> { static abstract explicit operator int(T value); }
interface IConvertSecond<T> where T : IConvertSecond<T> { static abstract explicit operator int(T value); }
struct Store : IFirst, ISecond, IAddFirst<Store>, IAddSecond<Store>, IConvertFirst<Store>, IConvertSecond<Store> {
    public int this[string key] {
        get { return key.Length; }
    }
    int IFirst.this[int index] {
        get { return index; }
    }
    int ISecond.this[int index] => index + 1;
    public static Store operator -(Store left, Store right) {
        return left;
    }
    static Store IAddFirst<Store>.operator +(Store left, Store right) {
        return left;
    }
    static Store IAddSecond<Store>.operator +(Store left, Store right) {
        return right;
    }
    static explicit IConvertFirst<Store>.operator int(Store value) {
        return 1;
    }
    static explicit IConvertSecond<Store>.operator int(Store value) {
        return 2;
    }
}
"#;
    let spans = csharp::collect(source).unwrap();
    assert_eq!(
        declarations::select_enclosing(&spans, 9),
        Some("Store::this[string]::get")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 12),
        Some("Store::IFirst .this[int]::get")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 14),
        Some("Store::ISecond .this[int]")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 16),
        Some("Store::operator -(Store,Store)")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 19),
        Some("Store::IAddFirst < Store > .operator +(Store,Store)")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 22),
        Some("Store::IAddSecond < Store > .operator +(Store,Store)")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 25),
        Some("Store::IConvertFirst < Store > .operator int(Store)")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 28),
        Some("Store::IConvertSecond < Store > .operator int(Store)")
    );
}

#[test]
fn csharp_preserves_explicit_indexer_and_operator_keys_across_generic_formatting() {
    let compact = r#"interface IStore<T, U> { int this[int index] { get; } }
interface IAdd<T, U> { static abstract T operator +(T left, T right); }
struct Store : IStore<int, string>, IAdd<Store, int> {
    int IStore<int,string>.this[int index] {
        get { return index; }
    }
    static Store IAdd<Store,int>.operator +(Store left, Store right) {
        return left;
    }
}
"#;
    let spaced = r#"interface IStore<T, U> { int this[int index] { get; } }
interface IAdd<T, U> { static abstract T operator +(T left, T right); }
struct Store : IStore<int, string>, IAdd<Store, int> {
    int IStore<int, string>.this[int index] {
        get { return index; }
    }
    static Store IAdd<Store, int>.operator +(Store left, Store right) {
        return left;
    }
}
"#;
    let compact_spans = csharp::collect(compact).unwrap();
    let spaced_spans = csharp::collect(spaced).unwrap();
    assert_eq!(
        declarations::select_enclosing(&compact_spans, 5),
        declarations::select_enclosing(&spaced_spans, 5)
    );
    assert_eq!(
        declarations::select_enclosing(&compact_spans, 8),
        declarations::select_enclosing(&spaced_spans, 8)
    );
}
