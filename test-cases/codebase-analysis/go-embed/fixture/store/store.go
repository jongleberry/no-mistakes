package store

import "embed"

//go:embed queries/*.sql
var files embed.FS

func Get() string {
	b, _ := files.ReadFile("queries/Get.sql")
	return string(b)
}
