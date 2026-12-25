package notify

import (
	"context"
	nethttp "net/http"

	"github.com/jackc/pgx/v5/pgxpool"
)

func ping(url string) error {
	resp, err := nethttp.Get(url)
	if err != nil {
		return err
	}
	return resp.Body.Close()
}

// The pool goes to a helper that sends a request and only reads the settings of the pool.
func pingWithSettings(pool *pgxpool.Pool, url string) (int32, error) {
	resp, err := nethttp.Get(url)
	if err != nil {
		return 0, err
	}
	return pool.Config().MaxConns, resp.Body.Close()
}

func pingTwice(url string) error {
	return ping(url)
}

func ThroughHelpers(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	url := "https://example.com/health"
	if err := ping(url); err != nil { // reported
		return err
	}
	if err := pingTwice(url); err != nil { // reported
		return err
	}
	_, err = pingWithSettings(pool, url) // reported, and clean without net/http
	return err
}
