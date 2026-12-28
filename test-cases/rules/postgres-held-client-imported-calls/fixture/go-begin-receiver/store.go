package store

import (
	"context"
	"database/sql"
	"net/http"

	"github.com/jackc/pgx/v5"
)

type kiln struct{ pool *sql.DB }
type loom struct{ tx pgx.Tx }
type shop struct{ source *kiln }

func (k *kiln) Begin() *sql.DB { return k.pool }
func (l loom) Begin() pgx.Tx   { return l.tx }

func viaFactory(ctx context.Context, f *kiln) {
	db := f.Begin()
	conn, err := db.Conn(ctx)
	if err != nil {
		return
	}
	defer conn.Close()
	http.Get("https://example.org")
}

func viaField(ctx context.Context, s shop, swap bool) {
	f := s.source
	if swap {
		f = s.source
	}
	db := f.Begin()
	conn, err := db.Conn(ctx)
	if err != nil {
		return
	}
	defer conn.Close()
	http.Get("https://example.org")
}

func transaction(ctx context.Context, f loom) {
	tx := f.Begin()
	nested, err := tx.Begin(ctx)
	if err != nil {
		return
	}
	defer nested.Rollback(ctx)
	_ = nested.Conn()
	http.Get("https://example.org")
}

func pool(db *sql.DB) {
	tx, err := db.Begin()
	if err != nil {
		return
	}
	defer tx.Rollback()
	http.Get("https://example.org")
}

func unreadable(ctx context.Context, f source) {
	db := f.Begin()
	conn, err := db.Conn(ctx)
	if err != nil {
		return
	}
	defer conn.Close()
	http.Get("https://example.org")
}

func released(ctx context.Context, pool *sql.DB) {
	var f kiln = kiln{pool: pool}
	db := f.Begin()
	conn, err := db.Conn(ctx)
	if err != nil {
		return
	}
	conn.Close()
	http.Get("https://example.org")
}
