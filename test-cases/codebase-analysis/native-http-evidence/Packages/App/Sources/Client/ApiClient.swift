import Foundation

func sendOrder() {
    var req = URLRequest(url: URL(string: "/api/v1/orders")!)
    req.httpMethod = "POST"
    URLSession.shared.dataTask(with: req).resume()
}

func deleteOrderWrongVerb() {
    var req = URLRequest(url: URL(string: "/api/v1/orders")!)
    req.httpMethod = "DELETE"
    URLSession.shared.dataTask(with: req).resume()
}

func externalCall() {
    var req = URLRequest(url: URL(string: "https://example.invalid/api/v1/orders")!)
    req.httpMethod = "POST"
    URLSession.shared.dataTask(with: req).resume()
}
