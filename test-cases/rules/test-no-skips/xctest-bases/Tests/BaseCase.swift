import XCTest

class BaseCase: XCTestCase {
    func signIn() {}
}

class GenericCase<Item>: BaseCase {}

typealias AppCase = BaseCase

class PlainHelper {}

protocol Fetching {}
