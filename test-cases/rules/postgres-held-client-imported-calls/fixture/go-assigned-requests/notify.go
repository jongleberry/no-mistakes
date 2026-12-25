package notify

import (
	"context"
	"net/http"
	"strings"

	"github.com/jackc/pgx/v5/pgxpool"
	"golang.org/x/sync/semaphore"
)

func Shipped(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	resp, err := http.Get("https://example.com/shipped") // reported
	if err != nil {
		return err
	}
	return resp.Body.Close()
}

func Warm(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	http.Get("https://example.com/warm") // reported
	return nil
}

func OtherForms(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	var resp *http.Response
	resp, err = http.Head("https://example.com/head") // reported
	if _, err := http.PostForm("https://example.com/form", nil); err != nil { // reported
		return err
	}
	var posted, _ = http.Post("https://example.com/post", "text/plain", strings.NewReader("paid")) // reported
	_, _ = resp, posted
	return err
}

func AfterRelease(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	conn.Release()
	resp, err := http.Get("https://example.com/later") // clean: released
	if err != nil {
		return err
	}
	return resp.Body.Close()
}

// These calls build a value and send nothing.
func BuildsValues(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	req, err := http.NewRequestWithContext(ctx, "GET", "https://example.com/queued", nil) // clean
	mux := http.NewServeMux()                                                             // clean
	text := http.StatusText(200)                                                          // clean
	_, _, _ = req, mux, text
	return err
}

func SemaphoreIsNoPool(ctx context.Context) error {
	sem := semaphore.NewWeighted(1)
	if err := sem.Acquire(ctx, 1); err != nil {
		return err
	}
	defer sem.Release(1)
	resp, err := http.Get("https://example.com/limited") // clean: no connection
	if err != nil {
		return err
	}
	return resp.Body.Close()
}
