package checks
import ops.EmptyTest
class EmptyChildTest : EmptyTest() { @kotlin.test.Test fun verify() = check(true) }
