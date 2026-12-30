//go:build linux

package cyclea

import "example.org/promotedchain/cycleb"

type A struct{ cycleb.B }
