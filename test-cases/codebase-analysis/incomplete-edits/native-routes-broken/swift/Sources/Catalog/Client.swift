import Foundation

public func fetchItems() {
    var req = URLRequest(url: URL(string: "/api/items")!)
    req.httpMethod = "GET"
    URLSession.shared.dataTask(with: req).resume()
}
