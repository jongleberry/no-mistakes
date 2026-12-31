import Kit

public func readVisibleCounter(_ counter: Counter) -> String {
    let _ = counter.count
    let _ = counter.label
    let _ = counter.stage
    let _ = counter.computedLabel
    counter.resetCounter()
    let _ = TemplateFormatter().afterTemplate
    let _ = defaultBanner
    return formatBanner(counter.label)
}
