import Vapor
import Foundation

func routes(_ app: Application, session: URLSession) {
    app.get("items", ":id") { req in
        let id = req.parameters.get("id")
        let name = req.parameters.get("name")
        let limit = try req.query.get(Int.self, at: "limit")
        let page = try req.query.get(Int.self, at: "page")
        let auth = req.headers.first(name: "Authorization")
        let accept = req.headers.first(name: "Accept")
        let host = Environment.get("HOST")
        let port = Environment.get("PORT")
        let key = Environment.get("CACHE_KEY")
        let item = try await req.cache.get("item", as: String.self)
        let value = try await req.cache.get("value", as: Int.self)
        let row = try await req.repository.get(id)
        let tags = name.map { $0.lowercased() }
        let bytes = name?.data(using: .utf8)
        let body = req.storage.data(for: "item")
        let path = req.url.path.split(separator: "/")
        return "ok"
    }
}
