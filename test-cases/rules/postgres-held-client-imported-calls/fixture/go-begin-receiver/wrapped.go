package store

import (
	"context"
	db "database/sql"

	"github.com/jackc/pgx/v5"
)

type wrappedSQL struct{ *db.Tx }
type wrappedPG struct{ pgx.Tx }
type sqlStore struct{ tx wrappedSQL }
type pgStore struct{ tx wrappedPG }

func (s sqlStore) Begin() wrappedSQL { return s.tx }
func (s pgStore) Begin() wrappedPG   { return s.tx }

func wrapped(ctx context.Context, pool *db.DB, s sqlStore, p pgStore) {
	conn, err := pool.Conn(ctx)
	if err != nil {
		return
	}
	defer conn.Close()
	tx := s.Begin()
	tx.Exec("SELECT 1")
	pg := p.Begin()
	nested, err := pg.Begin(ctx)
	if err != nil {
		return
	}
	defer nested.Rollback(ctx)
}
