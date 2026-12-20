import Foundation

func probeOrders() {
    var req = URLRequest(url: URL(string: "/api/v1/orders")!)
    req.httpMethod = "HEAD"
    URLSession.shared.dataTask(with: req).resume()
}
