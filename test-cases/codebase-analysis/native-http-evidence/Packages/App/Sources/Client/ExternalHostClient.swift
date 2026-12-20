import Foundation

func externalCall() {
    var req = URLRequest(url: URL(string: "https://example.invalid/api/v1/orders")!)
    req.httpMethod = "POST"
    URLSession.shared.dataTask(with: req).resume()
}
