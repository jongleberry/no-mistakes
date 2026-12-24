use super::super::tests::{fixture_root, plan_args};
use super::package_identity;
use crate::codebase::ts_source::relative_slash_path;
use crate::swift_api;
use crate::tests::TestPlan;
use std::path::Path;

const WORKSPACE: &str = "swift-xcode-workspace-packages";
const UNCERTAIN: &str = "swift-xcode-workspace-package-uncertain";
const SHOP: &str = "ios/Shop/ShopTests/ShopScreenTests.swift";

fn plan(case: &str, config: Option<&str>, changed: &str) -> TestPlan {
    let root = fixture_root(case);
    let mut args = plan_args(&root, changed);
    args.config = config.map(|name| root.join(name));
    crate::tests::plan::generate_plan(&args).expect("generate plan")
}

fn selected(plan: &TestPlan) -> Vec<&str> {
    plan.selected_tests
        .iter()
        .map(|test| test.test_file.as_str())
        .collect()
}

#[test]
fn workspace_packages_reach_the_app_that_links_them() {
    let catalog = "ios/Packages/Catalog/Tests/CatalogTests/ProductTests.swift";
    let checkout = "ios/Packages/Checkout/Tests/CheckoutTests/CartTests.swift";
    let money = "ios/Packages/Money/Tests/MoneyTests/PriceTests.swift";
    let kit = "ios/Packages/TestKit/Tests/TestKitTests/SampleTests.swift";
    let printer = "ios/Packages/Printing/Tests/KioskPrinterTests/PrinterTests.swift";
    for (changed, expected) in [
        // Product `CatalogKit` of target `Catalog`.
        ("Catalog/Sources/Catalog/Product.swift", vec![catalog, SHOP]),
        ("Catalog/Package.swift", vec![catalog, SHOP]),
        ("Checkout/Sources/Checkout/Cart.swift", vec![checkout, SHOP]),
        // Not in the workspace: `Checkout` depends on it by path.
        (
            "Money/Sources/Money/Price.swift",
            vec![checkout, money, SHOP],
        ),
        // Linked by the test target only.
        ("TestKit/Sources/TestKit/Sample.swift", vec![kit, SHOP]),
        // `Kiosk` links a product with the name of a target that is not a product.
        ("Printing/Sources/KioskPrinter/Printer.swift", vec![printer]),
    ] {
        let plan = plan(WORKSPACE, None, &format!("ios/Packages/{changed}"));
        assert_eq!(selected(&plan), expected, "{changed}");
        assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    }
    let report = swift_api::analyze_project(&fixture_root(WORKSPACE), None).expect("analyze");
    let importers = report.importers("ios/Packages/Catalog/Sources/Catalog/Product.swift");
    let files: Vec<_> = importers.iter().map(|row| row.file.as_str()).collect();
    assert_eq!(files, [catalog, "ios/Shop/Shop/ShopScreen.swift", SHOP]);
}

#[test]
fn narrowing_options_limit_the_linked_packages() {
    let product = "ios/Packages/Catalog/Sources/Catalog/Product.swift";
    let excluded = plan(WORKSPACE, Some("policy.no-mistakes.yml"), product);
    assert_eq!(selected(&excluded), [SHOP]);
    // Without the workspace nothing says where the package is.
    let project = plan(WORKSPACE, Some("project-only.no-mistakes.yml"), product);
    assert!(selected(&project).is_empty(), "{project:?}");
    let skipped = plan(
        WORKSPACE,
        Some("excluded.no-mistakes.yml"),
        "ios/Packages/Money/Sources/Money/Price.swift",
    );
    assert!(selected(&skipped).is_empty(), "{skipped:?}");
    let mut args = plan_args(&fixture_root(WORKSPACE), product);
    args.limit_files = Some(1);
    let limited = crate::tests::plan::generate_plan(&args).expect("generate limited plan");
    assert_eq!(selected(&limited).len(), 1, "{limited:?}");
}

#[test]
fn package_references_and_folders_link_the_package() {
    let case = "swift-xcode-workspace-package-references";
    let shared = plan(
        case,
        None,
        "explicit/Packages/Catalog/Sources/Catalog/Product.swift",
    );
    // `Shop` has the package reference, `Admin` only names the product.
    assert_eq!(
        selected(&shared),
        [
            "explicit/Admin/AdminTests/AdminScreenTests.swift",
            "explicit/Packages/Catalog/Tests/CatalogTests/ProductTests.swift",
            "explicit/Shop/ShopTests/ShopScreenTests.swift",
        ]
    );
    let nested = plan(
        case,
        None,
        "nested/Packages/Catalog/Sources/Catalog/Product.swift",
    );
    assert_eq!(
        selected(&nested),
        [
            "nested/Packages/Catalog/Tests/CatalogTests/ProductTests.swift",
            "nested/ShopTests/ShopScreenTests.swift",
        ]
    );

    let case = "swift-xcode-package-folder-reference";
    let folder = plan(
        case,
        None,
        "ios/Packages/Catalog/Sources/Catalog/Product.swift",
    );
    assert_eq!(
        selected(&folder),
        [
            "ios/Packages/Catalog/Tests/CatalogTests/ProductTests.swift",
            SHOP
        ]
    );
    // A group is not a package reference, even when its folder holds a manifest.
    let group = plan(case, None, "ios/Tools/Sources/Tools/Lint.swift");
    assert!(selected(&group).is_empty(), "{group:?}");
}

#[test]
fn local_packages_are_identified_by_their_folder() {
    let identity = package_identity(Path::new("ios/Packages/Networking"));
    assert_eq!(identity, "networking");
    assert_eq!(package_identity(Path::new("/")), "");
}

#[test]
fn a_script_target_is_not_a_missing_package_product() {
    let palette = "ios/Packages/Theme/Sources/Theme/Palette.swift";
    let plan = plan("swift-xcode-workspace-script-target", None, palette);
    // `Shop` depends on the aggregate target `SwiftLint` and links `Theme`.
    assert_eq!(selected(&plan), [SHOP]);
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
}

#[test]
fn uncertain_products_are_reported_and_other_remote_packages_stay_external() {
    let app = |name: &str| format!("ios/{name}/{name}Tests/{name}ScreenTests.swift");
    for (changed, apps) in [
        // `Broken` references `Theme` itself, but `ThemeOld` offers it too.
        (
            "Packages/Theme/Sources/Theme/Palette.swift",
            vec!["Broken", "Shop"],
        ),
        (
            "Legacy/ThemeOld/Sources/ThemeOld/OldPalette.swift",
            vec!["Broken", "Shop"],
        ),
        // `Fork` links the remote package that the local one replaces.
        (
            "Packages/Networking/Sources/Networking/Client.swift",
            vec!["Broken", "Fork"],
        ),
        // `Shop` links `Images` of the remote package `image-cache`.
        ("Packages/Images/Sources/Images/Thumbnail.swift", vec![]),
        // The products cannot be read, but a target has the name `Fork` links.
        (
            "Packages/Generated/Sources/IconSet/Icon.swift",
            vec!["Fork"],
        ),
    ] {
        let plan = plan(UNCERTAIN, None, &format!("ios/{changed}"));
        let selected_apps: Vec<_> = selected(&plan)
            .into_iter()
            .filter(|file| file.ends_with("ScreenTests.swift"))
            .collect();
        let expected: Vec<_> = apps.into_iter().map(app).collect();
        assert_eq!(selected_apps, expected, "{changed}");
    }
    let root = fixture_root(UNCERTAIN);
    let report = swift_api::analyze_project(&root, None).expect("analyze uncertain packages");
    let warnings: Vec<_> = report
        .warnings()
        .iter()
        .map(|warning| {
            let file = relative_slash_path(&root, &root.join(&warning.file));
            format!("{file}: {}", warning.message)
        })
        .collect();
    let start = |app: &str| {
        format!("ios/{app}/{app}.xcodeproj/project.pbxproj: Incomplete Xcode project analysis. ")
    };
    assert_eq!(
        warnings,
        [
            start("Broken") + "Package product `Theme` of target `Broken` is offered by more than one local package, so all of them are linked. Rename one of the products",
            start("Broken") + "Target `Broken` links package product `NetworkingKit` from package reference `PKG_GONE`, which is missing or incomplete in the project. In Xcode, remove the product from the target and add it again",
            start("Fork") + "Package product `IconSet` of target `Fork` is in a local package that could be read only in part. Write the product names and targets of each `Package.swift` as literals",
            start("Shop") + "Package product `Icons` of target `Shop` is not in a local package that could be read. Write the product names and targets of each `Package.swift` as literals",
            start("Shop") + "Package product `Theme` of target `Shop` is offered by more than one local package, so all of them are linked. Rename one of the products",
        ]
    );
}

#[test]
fn packages_read_only_in_part_are_linked_and_reported() {
    let case = "swift-xcode-workspace-partial-packages";
    let admin = "ios/Admin/AdminTests/AdminScreenTests.swift";
    for (package, expected) in [
        // The product names its target through a constant of a type, so only the
        // package is known.
        ("Core", vec![]),
        ("Feeds", vec![admin, SHOP]),
        ("Kit", vec![]),
        // `Shop` references `Theme`, and `Skins` offers a product `Theme` too.
        ("Theme", vec![SHOP]),
        ("Skins", vec![SHOP]),
        // `Shop` depends on a script target with the name of this product.
        ("Lint", vec![]),
        // Only the target with the name of the product is known.
        ("Palette", vec![admin, SHOP]),
    ] {
        let changed = format!("ios/Packages/{package}/Sources/{package}/{package}Value.swift");
        assert_eq!(selected(&plan(case, None, &changed)), expected, "{package}");
    }
    let manifest = plan(case, None, "ios/Packages/Core/Package.swift");
    assert_eq!(selected(&manifest), [admin, SHOP]);
    let report = swift_api::analyze_project(&fixture_root(case), None).expect("analyze");
    let warnings: Vec<_> = report
        .warnings()
        .iter()
        .map(|warning| {
            let message = warning.message.as_str();
            let start = "Incomplete Xcode project analysis. Package product ";
            let message = message.strip_prefix(start).expect("a product");
            message.split_once(". ").expect("a fix").0
        })
        .collect();
    let part = "is in a local package that could be read only in part";
    let none = "is not in a local package that could be read";
    assert_eq!(
        warnings,
        [
            format!("`CoreKit` of target `Admin` {part}"),
            format!("`FeedKit` of target `Admin` {part}"),
            format!("`Palette` of target `Admin` {part}"),
            format!("`CoreKit` of target `Shop` {part}"),
            format!("`FeedKit` of target `Shop` {part}"),
            format!("`KitPro` of target `Shop` {none}"),
            format!("`Palette` of target `Shop` {part}"),
            "`Theme` of target `Shop` may be offered by more than one local package, because not all of their products could be read, so all of them are linked".to_string(),
        ]
    );
}
