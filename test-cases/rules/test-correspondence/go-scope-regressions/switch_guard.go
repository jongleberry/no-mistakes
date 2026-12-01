package widget

func test() {
	switch target := target().(type) {
	default:
		_ = target
	}
}
