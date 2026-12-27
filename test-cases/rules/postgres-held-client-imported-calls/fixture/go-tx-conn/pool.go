package store

import (
	"context"
	"database/sql"
	"net/http"

	driver "github.com/jackc/pgx/v4"
	"github.com/jackc/pgx/v5/pgxpool"
)

func access(tx driver.Tx, pooled *pgxpool.Tx, conn *pgxpool.Conn) {
	_ = tx.Conn()
	_ = pooled.Conn()
	_ = conn.Conn()
}

func checkout(ctx context.Context, db *sql.DB) {
	conn, err := db.Conn(ctx)
	if err != nil {
		return
	}
	defer conn.Close()
	http.Get("https://example.org")
}
