public func noImportsCalls() {
    _ = SharedRecord(v: 1)
    SafeKit.run()
}
