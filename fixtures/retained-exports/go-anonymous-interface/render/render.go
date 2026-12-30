package render

func Show(interface{ Param() string }) {}

func Make() interface{ Result() string } { return nil }

type Box struct{ H interface{ Field() string } }

func Check(v any) {
	type local interface{ Local() string }
	_, _ = v.(local)
}
