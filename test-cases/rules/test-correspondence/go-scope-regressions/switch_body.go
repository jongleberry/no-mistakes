package widget

func test(value any) {
	switch target := value.(type) {
	case int:
		_ = target
	default:
		_ = target
	}
}
