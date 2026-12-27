import kotlin.test.Ignore

class Legacy {
    @Ignore @org.junit.Test fun legacy() { verify() }
    @Ignore @kotlin.test.Test fun nativeTest() { checkNative() }
}
