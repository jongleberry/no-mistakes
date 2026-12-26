import Foundation

public struct CleanClient {
    public init() {}

    public func load() {
        let url = URL(string: "/api/clean")!
        var req = URLRequest(url: url)
        req.httpMethod = "GET"
        URLSession.shared.dataTask(with: req).resume()
    }
}
