package records

import "example.org/storage"

func lookup() {
	client := storage.Open()
	client.Query(ctx, input)
	storage.Client.Scan(ctx, input)
	storage.Open().GetItem(ctx, input)
	rows.Scan(&value)
	sql.Query("select ?", value)
	client.Close()
}
