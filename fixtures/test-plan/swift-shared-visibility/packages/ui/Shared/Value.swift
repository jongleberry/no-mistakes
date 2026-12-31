public struct PublicWidget {}

fileprivate extension PublicWidget {
    func localWidgetLabel() -> String { "private" }
}
