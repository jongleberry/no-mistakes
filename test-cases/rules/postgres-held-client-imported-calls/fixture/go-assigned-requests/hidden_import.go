package notify

import (
	"context"
	"net/http"

	"github.com/jackc/pgx/v5/pgxpool"
)

// cache reads from memory.
type cache struct{ values map[string]string }

func (c cache) Get(key string) (string, error) { return c.values[key], nil }

type deps struct{ http *http.Client }

func HiddenByParameter(ctx context.Context, pool *pgxpool.Pool, http cache) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	value, err := http.Get("orders") // clean: the parameter, not the package
	_ = value
	return err
}

func HiddenByVariable(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	http := cache{}
	return func() error {
		value, err := http.Get("orders") // clean: the variable, not the package
		_ = value
		return err
	}()
}

func FieldHidesNothing(ctx context.Context, pool *pgxpool.Pool, client *http.Client) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	set := deps{http: client}
	resp, err := http.Get("https://example.com/field") // reported
	_, _ = set, resp
	return err
}
