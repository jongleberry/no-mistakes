@_exported import CoreSub

extension CoreSub.QualifiedProd {}

public func useSub() -> Int {
    _ = CoreSub.QualifiedProd()
    return CoreSub.subConst
}

func sameTargetQual() -> Int {
    CoreMain.internalMainHelper()
}

internal func internalMainHelper() -> Int {
    1
}
