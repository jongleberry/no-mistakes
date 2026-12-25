import Combine
import Foundation

public final class Saver {
    let saved = PassthroughSubject<Void, Never>()
    let started: Void = ()
    var last: (Int, Void) = (0, ())

    public init() {}

    public func save(completion: @escaping (Result<Void, Error>) -> Void) {
        completion(.success(()))
        saved.send(())
    }

    public func wait(_ value: Void = ()) async throws {
        try await withCheckedThrowingContinuation { (next: CheckedContinuation<Void, Error>) in
            next.resume(returning: ())
        }
    }

    func reset(to value: Void, _ cached: Void?) -> Void {
        let current: Void = cached ?? ()
        last = (1, last.0 > 0 ? () : current)
        return ()
    }

    func finish(_ results: [Int]) -> [Void] {
        // Nothing to hand back.
        saved.send(( /* nothing */ ))
        return results.map { _ in () }
    }

    func report(_ result: Result<Void, Error>, as text: Any) -> String {
        switch result {
        case .success(()):
            // swiftlint:disable:next force_cast
            return text as! String
        case .failure(let error) where error is CancellationError:
            return "cancelled"
        case .failure:
            return "failed"
        }
    }
}
