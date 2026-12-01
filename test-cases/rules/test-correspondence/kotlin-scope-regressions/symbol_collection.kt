
package com.example.app

import com.example.lib.Helper
import com.example.lib.Other as Alias
import com.example.star.*

private fun hidden() {}
fun String.extension() {}
fun exported(param: Int): Int {
    fun local() {}
    val value = compute(param)
    local()
    val lambda = { x: Int -> x + 1 }
    helper(value)
    val ref = ::topLevel
    val own: com.example.app.Own = Own()
    val foreign: com.example.lib.Foreign = Foreign()
    val callback: (Int) -> Int = { it }
    try {} catch (e: Exception) {}
    for (i in 1..3) {}
    return 0
}
class Box(val size: Int) { fun measure() = size }
