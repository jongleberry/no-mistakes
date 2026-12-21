import Foundation

func deleteOrderWrongVerb() {
    var req = URLRequest(url: URL(string: "/api/v1/orders")!)
    req.httpMethod = "DELETE"
    URLSession.shared.dataTask(with: req).resume()
}
