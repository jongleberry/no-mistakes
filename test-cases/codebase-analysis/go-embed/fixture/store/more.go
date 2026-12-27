package store

import alias "embed"

//go:embed assets all:all `file name.txt` "escaped\x20name.txt"
//go:embed "file\040name.txt" "escaped\u0020name.txt"
//go:embed direct/* letter[0-9]?.txt
//go:embed [[]*.json
var extra alias.FS

//go:embed one.sql
var one string

const example = `
//go:embed ignored.txt
`

var (
	//go:embed stars/**/item star[^a-z].txt
	others alias.FS
)
