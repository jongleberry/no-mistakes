package orders

import (
	"context"
	"example.invalid/courier"
	"example.invalid/custom/sql"
)

func nonDriverSqlClean(ctx context.Context, db *sql.DB) {
	conn, _ := db.Conn(ctx)
	courier.Send(ctx)
	conn.Close()
}
