public func brokenInterpSample() -> String {
    let interpFallbackToken = "x"
    return "unterminated \(interpFallbackToken"
}

public struct AfterBrokenInterp {}
