package aliasuser

import foo "example.org/promotedchain/aliaswrap"

type Fields struct{ AliasWrapper int }

type AliasInterface interface {
	AliasOnly() string
}

var bar Fields
var _ = bar.AliasWrapper
var _ = foo.Keep
