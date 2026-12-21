public protocol SubProto {}
public let subConst: Int = 1
package struct PackageTestOnly { public init() {} }
public struct ChainedTarget { public init() {} }
public typealias MidAlias = ChainedTarget
public typealias TopAlias = MidAlias
public struct QualifiedProd { public init() {} }
public typealias UserID = String
public typealias TestOnlyProdAlias = QualifiedProd
