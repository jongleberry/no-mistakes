use super::*;

#[test]
fn resolves_exact_relative_and_multi_segment_suffix_without_bare_names() {
    let root = Path::new("/repo");
    let candidates = vec![
        root.join("App/Pages/BannerPage.xaml"),
        root.join("App/Pages/OtherPage.xaml"),
        root.join("packages/ui/Sources/UI/Banner.swift"),
    ];
    let index = NativeFileReadIndex::new(root, &candidates);
    let reader = root.join("Core.Tests/BannerBindingTests.cs");
    let owner = root.join("Core.Tests");

    assert_eq!(
        index.resolve(
            &reader,
            Some(&owner),
            &["App".into(), "Pages".into(), "BannerPage.xaml".into()],
        ),
        vec![candidates[0].as_path()]
    );
    assert_eq!(
        index.resolve(
            &reader,
            Some(&owner),
            &["..".into(), "App".into(), "Pages".into(), "OtherPage.xaml".into()],
        ),
        vec![candidates[1].as_path()]
    );
    assert_eq!(
        index.resolve(
            &reader,
            Some(&owner),
            &["Pages".into(), "BannerPage.xaml".into()],
        ),
        vec![candidates[0].as_path()]
    );
    // Bare filename must never match across unrelated directories.
    assert!(index
        .resolve(&reader, Some(&owner), &["BannerPage.xaml".into()])
        .is_empty());
    // Absolute, URL, and wildcard paths are rejected.
    for rejected in [
        vec!["/etc/passwd".into()],
        vec!["https://example.invalid/a/b.xaml".into()],
        vec!["App".into(), "Pages".into(), "*.xaml".into()],
        vec!["App".into(), "Pages".into(), "$(Name).xaml".into()],
    ] {
        assert!(
            index.resolve(&reader, Some(&owner), &rejected).is_empty(),
            "{rejected:?}"
        );
    }
}
