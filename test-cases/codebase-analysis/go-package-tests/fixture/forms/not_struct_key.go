package forms

type Quota struct{ limit int }

var StructKey = Quota{limit: 3}
