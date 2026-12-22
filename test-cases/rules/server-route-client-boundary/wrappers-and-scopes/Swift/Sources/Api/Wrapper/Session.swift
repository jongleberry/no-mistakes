import Foundation

final class WrapperService {
    let member = SessionWrapper(URLSession.shared)

    func load(url: URL) async throws {
        let local = SessionWrapper(URLSession.shared)
        let explicitInit = SessionWrapper.init(URLSession.shared)
        _ = try await local.data(from: url)
        _ = try await explicitInit.data(from: url)
        _ = try await member.data(from: url)
        _ = try await self.member.data(from: url)
    }

    func register() {
        makeRouter().get("/items") { _ in "ok" }
    }
}
