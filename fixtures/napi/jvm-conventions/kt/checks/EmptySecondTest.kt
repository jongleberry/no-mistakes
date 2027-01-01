package checks
import ops.EmptyTest
class EmptySecondTest : EmptyTest() { @kotlin.test.Test fun verify() = check(true) }
