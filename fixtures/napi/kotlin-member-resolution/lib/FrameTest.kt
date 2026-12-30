package mural

import kotlin.test.Test

class FrameTest {
    @Test fun verify() { check(Frame().title() == "frame") }
}
