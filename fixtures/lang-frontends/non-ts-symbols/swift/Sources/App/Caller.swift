struct Caller {
    let client = GreeterClient()
    let message = formatGreeting("world")
    let tagged = #greetingMacro("x")
    let interpolated = "\(Greeter())"
    let ignored = "stringOnlySwiftFunc() unusedSwiftFunc()"
    let ignoredMultiline = """
    stringOnlySwiftFunc()
    """
}
