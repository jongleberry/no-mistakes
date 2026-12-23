package orders

import (
	"context"
	"example.invalid/courier"
	"example.invalid/ledger"
	"example.invalid/registry"
	"github.com/jackc/pgx/v5/pgxpool"
	"net/url"
	"os/exec"
)

type store struct {
	shared *pgxpool.Pool
}

type command struct{}

func (command) Exec(ctx context.Context, name string) {}

func (s *store) db() *pgxpool.Pool { return s.shared }

func getPool() *pgxpool.Pool { return registry.Default() }

func newCommand() command { return command{} }

func parseTarget(raw string) *url.URL {
	target, _ := url.Parse(raw)
	return target
}

func computedPool(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	getPool().Exec(ctx, "select 1") // reported: unanalyzable
	conn.Release()
	getPool().Exec(ctx, "select 2")
}

func computedPoolMethod(ctx context.Context, s *store) {
	conn, _ := s.shared.Acquire(ctx)
	s.db().QueryRow(ctx, "select 1") // reported: unanalyzable
	conn.Release()
	s.db().QueryRow(ctx, "select 2")
}

func importedFactory(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	registry.Default().Query(ctx, "select 1") // reported: unanalyzable
	conn.Release()
	registry.Default().Query(ctx, "select 2")
}

func indexedPool(ctx context.Context, pool *pgxpool.Pool, shards []*pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	shards[0].Exec(ctx, "select 1") // reported: unanalyzable
	conn.Release()
}

func assertedPool(ctx context.Context, pool *pgxpool.Pool, value any) {
	conn, _ := pool.Acquire(ctx)
	value.(*pgxpool.Pool).Exec(ctx, "select 1") // reported: unanalyzable
	conn.Release()
}

func unrelatedReceiversClean(ctx context.Context, pool *pgxpool.Pool, raw string, value any) {
	conn, _ := pool.Acquire(ctx)
	conn.Conn().Exec(ctx, "select 1")
	parseTarget(raw).Query()
	ledger.Parse(raw).Query()
	newCommand().Exec(ctx, "archive")
	command{}.Exec(ctx, "archive")
	(&command{}).Exec(ctx, "archive")
	value.(command).Exec(ctx, "archive")
	exec.CommandContext(ctx, "archive").Run()
	conn.Release()
	courier.Send(ctx)
}
