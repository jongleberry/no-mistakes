@testable import CoreKit

func verifyExports() {
    _ = TestOnlyToken()
    _ = internalTestHelper()
    _ = TestOnlyAlias()
    _ = ProdModel()
    _ = sameFileHelper()
    _ = PlatformHook()
    _ = SuppressedModel()
    AppEntry.main()
}
