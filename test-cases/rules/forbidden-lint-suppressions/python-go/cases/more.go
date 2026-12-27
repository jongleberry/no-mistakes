package checks

//lint:ignore SA1000 temporary migration
func F() {
	G() //nolint
	G() //nolint:all
	G() //nolint:errcheck,unused,errcheck // explanation
	G() //nolint:unprotected
	G() //nolint // documented
	G() //nolint:
	G() //nolint:unused, errcheck // reason
	G() //nolinting
	G() // nolint:errcheck
	G() //lint:ignore SA1000
	G() //nolint:errcheck,
	G() //nolint:,errcheck
	G() //nolint:errcheck,,unused
	G() //nolint: , , // no names
	G() //nolint: ERRcheck
	G() //nolint temporary workaround
	G() //nolint:errcheck note
}

var s = "//nolint:errcheck"
var raw = `
//nolint
`

/* //nolint:errcheck */

//lint:ignore SA* legacy
//lint:ignore * all checks
//lint:ignore SA1000, trailing comma
//lint:ignore ,SA1000,,SA*, list
//lint:ignore SA1?0[0-2] range
//lint:file-ignore SA1000 whole file
//lint:file-ignore SA[^2]000 negated
//lint:file-ignore ST* prefix
//lint:ignore S?10?? prefix overlap
//lint:ignore ST20* unrelated prefix
//lint:ignore SA[ invalid
//lint:ignore ,, empty
//lint:ignore SA1000- extra
//lint:file-ignore SA1000
//lint:ignore SA\1000 escaped digit
