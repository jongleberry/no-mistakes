import Foundation
func load(_ fallback: URLSession, url: URL, request: URLRequest) async throws {
    _ = try await pool().data(from: url)
    _ = try await pool().upload(for: request, from: payload)
    _ = try await pool().download(for: request)
}
