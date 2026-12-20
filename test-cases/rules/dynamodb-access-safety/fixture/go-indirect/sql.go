package records

import (
	sqlkit "database/sql"
	"example.org/storage"
)

func list(db *sqlkit.DB, rows *sqlkit.Rows, query string, id int, a, b *string) {
	db.Query(query, id)
	rows.Scan(a, b)
	(db).Query(query, id)
	other, _ := sqlkit.Open("driver", "source")
	other.Query(query, id)
}

func replaced(db *sqlkit.DB, query string, id int) {
	client := storage.Open()
	client = db
	client.Query(query, id)
}
