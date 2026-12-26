import Foundation

public struct Latin1ApiClient {
    public init() {}

    public func load() {
        let url = URL(string: "/api/latin1")!
        var req = URLRequest(url: url)
        req.httpMethod = "GET"
        URLSession.shared.dataTask(with: req).resume()
    }
}
