import Foundation

func fetchItems(url: URL, endpoint: String) async throws {
    _ = try await URLSession.shared.data(from: url)
    _ = AF.request(endpoint)
}
