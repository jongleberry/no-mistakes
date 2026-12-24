//go:build linux

package devices

import "github.com/jackc/pgx/v5/pgxpool"

type Registry struct {
	source *pgxpool.Pool
	name   string
	log    logger
}
