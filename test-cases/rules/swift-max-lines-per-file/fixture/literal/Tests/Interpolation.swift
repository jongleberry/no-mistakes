extension DefaultStringInterpolation {
    mutating func appendInterpolation(_ value: Int, suffix: String) {
        appendLiteral(String(value) + suffix)
    }
}

let result = """
\(
    /* explanation */
    42,
    // unit
    /* displayed after the value */
    suffix: " kg"
    /* end of argument */
)
"""
