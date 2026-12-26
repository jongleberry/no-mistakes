package dispatch

import (
	"context"
	"net/http"

	"github.com/jackc/pgx/v5/pgxpool"
)

type jobRunner struct{}

func (r *jobRunner) Next() *jobRunner { return r }
func (*jobRunner) Run()               {}

func startWorker(url string) *jobRunner {
	resp, err := http.Get(url)
	if err == nil {
		_ = resp.Body.Close()
	}
	return &jobRunner{}
}

func idleWorker() *jobRunner {
	return &jobRunner{}
}

func GoComputedReceiver(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	go startWorker("https://example.com/setup").Run() // reported
	return nil
}

func GoChainedComputedReceiver(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	go startWorker("https://example.com/chain").Next().Run() // reported
	return nil
}

func GoComputedReceiverAfterRelease(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	conn.Release()
	go startWorker("https://example.com/clean").Run()
	return nil
}

func GoIdleComputedReceiver(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	go idleWorker().Run()
	return nil
}

func GoClosureCallsReceiver(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	go func() {
		startWorker("https://example.com/inside").Run() // unproven
	}()
	return nil
}
