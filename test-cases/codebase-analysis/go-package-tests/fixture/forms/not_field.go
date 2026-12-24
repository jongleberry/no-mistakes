package forms

type Options struct{ limit int }

func (options Options) Size() int { return options.limit }
