import Foundation

func fetchItemsService(url: URL) async throws {
    _ = try await URLSession.shared.data(from: url)
}
