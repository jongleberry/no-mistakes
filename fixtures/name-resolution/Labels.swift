import Foundation

public typealias Stamp = Foundation.Date
public func format(_ date: Foundation.Date) -> String {
    date.description
}
