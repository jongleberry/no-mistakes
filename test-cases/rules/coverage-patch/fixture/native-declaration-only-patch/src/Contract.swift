import Foundation

public typealias ContractID = String

public protocol Contract: Sendable {
    var id: ContractID { get }
}

public enum ContractKind: String, Sendable {
    case direct
    case delegate
}
