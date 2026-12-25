package notify

import (
	"context"
	"net/http"

	"example.invalid/mailer"
	"github.com/jackc/pgx/v5/pgxpool"
)

func digest(pool *pgxpool.Pool, url string) error {
	mailer.Send(pool)
	resp, err := http.Get(url)
	if err != nil {
		return err
	}
	return resp.Body.Close()
}

// With both packages listed there is one finding. With neither, or with net/http allowed, the
// helper that takes the pool to an unknown package is still unanalyzable.
func SendsDigest(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	return digest(pool, "https://example.com/digest") // reported
}
