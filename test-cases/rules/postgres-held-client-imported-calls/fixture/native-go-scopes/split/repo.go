package split

import "github.com/jackc/pgx/v5/pgxpool"

type Repo[T any] struct {
	pool  *pgxpool.Pool
	items []T
}
