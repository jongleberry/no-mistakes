public struct RegexScanner {
    public func scan() {
        let regex = ##/foo } bar/##
        let regexFallbackToken = "x"
        _ = (regex, regexFallbackToken)
    }
}
