import Lib

func checkAll() throws {
    variadicSum(values: 1)
    _ = ifInit()
    _ = ifElse()
    ifBody()
    _ = shortIf
    _ = guardInit()
    _ = guardElse()
    _ = whileInit()
    _ = forInit()
    _ = captureInit()
    _ = captureShort
    _ = switchSubject()
    try catchBody()
    onlyTested()
}
