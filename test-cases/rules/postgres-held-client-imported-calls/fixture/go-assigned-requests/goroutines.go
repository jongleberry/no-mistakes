package notify

import (
	"context"
	"log"
	"net/http"

	"github.com/jackc/pgx/v5/pgxpool"
)

// The function may return, and release its connection, before the goroutine ends.
func StartsServer(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	go func() {
		err := http.ListenAndServe(":8080", nil) // reported: unanalyzable
		log.Println(err)
	}()
	go probe("https://example.com/started") // reported: unanalyzable
	startPing("https://example.com/later") // reported: unanalyzable
	_, err = conn.Exec(ctx, "select 1")
	return err
}

func probe(url string) error {
	resp, err := http.Get(url)
	if err != nil {
		return err
	}
	return resp.Body.Close()
}

func startPing(url string) {
	go func() {
		err := probe(url)
		log.Println(err)
	}()
}

func GoroutineHoldsItsOwn(ctx context.Context, pool *pgxpool.Pool) {
	go func() {
		conn, err := pool.Acquire(ctx)
		if err != nil {
			return
		}
		defer conn.Release()
		resp, err := http.Get("https://example.com/own") // reported
		_, _ = resp, err
	}()
	resp, err := http.Get("https://example.com/outside") // clean: only the goroutine holds one
	_, _ = resp, err
}

func AfterGoroutine(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	go log.Println("started")
	resp, err := http.Get("https://example.com/after") // reported
	if err != nil {
		return err
	}
	return resp.Body.Close()
}
