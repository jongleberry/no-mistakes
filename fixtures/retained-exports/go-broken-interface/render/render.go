package render

type Titled interface{ Title() string }

func Show(Titled) {}

func broken(
