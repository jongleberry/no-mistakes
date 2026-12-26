use super::SitesAtOffset;

#[test]
fn single_spelling_stays_inline_until_a_distinct_callback_shares_the_offset() {
    let mut sites = SitesAtOffset::default();
    assert_eq!(sites.get("read"), None);
    sites.insert("read".into(), (3, 7));
    sites.insert("read".into(), (3, 9));
    assert!(matches!(sites, SitesAtOffset::One(..)));
    assert_eq!(sites.get("read"), Some(&(3, 9)));
    assert_eq!(sites.get("onRead"), None);

    sites.insert("onRead".into(), (3, 13));
    assert!(matches!(sites, SitesAtOffset::Many(_)));
    sites.insert("read".into(), (3, 12));
    sites.insert("other".into(), (3, 18));
    assert_eq!(sites.get("read"), Some(&(3, 12)));
    assert_eq!(sites.get("onRead"), Some(&(3, 13)));
    assert_eq!(sites.get("other"), Some(&(3, 18)));
    assert_eq!(sites.get("missing"), None);
}
