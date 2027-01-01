private func trimmed(_ value: String) -> String {
    value.isEmpty ? "Untitled" : value
}

func caption(_ value: String) -> String {
    trimmed(value)
}
