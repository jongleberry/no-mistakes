import Combine
import Foundation

public final class Saver {
    let saved = PassthroughSubject<Void, Never>()
    let started: Void = Void()
    var last: (Int, Void) = (0, Void())

    public init() {}

    public func save(completion: @escaping (Result<Void, Error>) -> Void) {
        completion(.success(Void()))
        saved.send(Void())
    }

    public func wait(_ value: Void = Void()) async throws {
        try await withCheckedThrowingContinuation { (next: CheckedContinuation<Void, Error>) in
            next.resume(returning: Void())
        }
    }

    func reset(to value: Void, _ cached: Void?) -> Void {
        let current: Void = cached ?? Void()
        last = (1, last.0 > 0 ? Void() : current)
        return Void()
    }

    func finish(_ results: [Int]) -> [Void] {
        // Nothing to hand back.
        saved.send(Void( /* nothing */ ))
        return results.map { _ in Void() }
    }

    func report(_ result: Result<Void, Error>, as text: Any) -> String {
        switch result {
        case .success:
            // swiftlint:disable:next force_cast
            return text as! String
        case .failure(let error) where error is CancellationError:
            return "cancelled"
        case .failure:
            return "failed"
        }
    }
}
