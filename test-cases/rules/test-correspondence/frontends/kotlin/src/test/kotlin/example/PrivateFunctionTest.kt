package tests

import example.*

fun checkPrivateFunction() {
    check(privateScore() == 0)
}

private fun privateScore() = 0
