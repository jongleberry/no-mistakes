package mural

import kotlin.test.Test

class OverrideTest {
    @Test fun verify() { check(Derived().title() == "extension") }
}
