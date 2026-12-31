struct ModelConsumer { let value: PublicModel }

struct LocalWidget {
    func localWidgetLabel() -> String { "local" }
}

func render(_ widget: LocalWidget) -> String {
    widget.localWidgetLabel()
}
