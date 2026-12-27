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
