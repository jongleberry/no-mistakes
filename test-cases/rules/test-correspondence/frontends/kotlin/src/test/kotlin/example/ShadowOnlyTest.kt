package example

fun testsShadow(score: () -> Int) = check(score() == 42)
