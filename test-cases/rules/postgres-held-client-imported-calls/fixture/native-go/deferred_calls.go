package orders

import (
	"context"
	"example.invalid/courier"
	"github.com/jackc/pgx/v5/pgxpool"
)

// Deferred calls run last-in, first-out when the function returns.
func deferredCallBeforeRelease(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	defer courier.Send(ctx) // reported: external-call
	_, err = conn.Exec(ctx, "select 1")
	return err
}

func deferredCallAfterReleaseClean(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx)
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = conn.Exec(ctx, "select 1")
	return err
}

func deferredInitializerAcquireClean(ctx context.Context, pool *pgxpool.Pool) error {
	defer courier.Send(ctx)
	if conn, err := pool.Acquire(ctx); err != nil {
		return err
	} else {
		defer conn.Release()
		_, err = conn.Exec(ctx, "select 1")
		return err
	}
}

func deferredFuncInOrder(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	defer func() {
		courier.Send(ctx) // reported: external-call
		conn.Release()
	}()
	conn.Exec(ctx, "select 1")
}

func deferredFuncReleasesFirstClean(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	defer func() {
		conn.Release()
		courier.Send(ctx)
	}()
	conn.Exec(ctx, "select 1")
}

func deferredFuncReleasesInClosureClean(ctx context.Context, pool *pgxpool.Pool) {
	func() {
		conn, _ := pool.Acquire(ctx)
		defer func() { conn.Release() }()
		conn.Exec(ctx, "select 1")
	}()
	courier.Send(ctx)
}

func deferredFuncArgumentClean(ctx context.Context, pool *pgxpool.Pool) {
	func() {
		conn, _ := pool.Acquire(ctx)
		defer func(held *pgxpool.Conn) { held.Release() }(conn)
		conn.Exec(ctx, "select 1")
	}()
	courier.Send(ctx)
}

func deferredConditionalRelease(ctx context.Context, pool *pgxpool.Pool, keep bool) {
	func() {
		conn, _ := pool.Acquire(ctx)
		defer func() {
			if !keep {
				conn.Release()
			}
		}()
		conn.Exec(ctx, "select 1")
	}()
	courier.Send(ctx) // reported: external-call
}

func releaseDeferredInOneBranch(ctx context.Context, pool *pgxpool.Pool, flag bool) {
	defer courier.Send(ctx) // reported: external-call
	conn, _ := pool.Acquire(ctx)
	if flag {
		defer conn.Release()
	}
	conn.Exec(ctx, "select 1")
}

func acquireAndDeferInOneBranchClean(ctx context.Context, pool *pgxpool.Pool, flag bool) {
	defer courier.Send(ctx)
	if flag {
		conn, _ := pool.Acquire(ctx)
		defer conn.Release()
		conn.Exec(ctx, "select 1")
	}
}

func deferredPoolQuery(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	defer conn.Release()
	defer pool.Exec(ctx, "select 1") // reported: held-pool-query
	conn.Exec(ctx, "select 2")
}

func sendsWhenDone(ctx context.Context) {
	defer courier.Send(ctx)
}

func helperDefersCall(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	sendsWhenDone(ctx) // reported: external-call
	conn.Release()
	sendsWhenDone(ctx)
}

func failedAcquireClean(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		courier.Send(ctx)
		return err
	}
	conn.Release()
	return nil
}

func laterErrorStillHolds(ctx context.Context, pool *pgxpool.Pool) error {
	conn, err := pool.Acquire(ctx)
	if err != nil {
		return err
	}
	_, err = conn.Exec(ctx, "select 1")
	if err != nil {
		courier.Send(ctx) // reported: external-call
	}
	conn.Release()
	return err
}

func deferredNilCheckClean(ctx context.Context, pool *pgxpool.Pool, flag bool) {
	defer courier.Send(ctx)
	var conn *pgxpool.Conn
	defer func() {
		if conn != nil {
			conn.Release()
		}
	}()
	if flag {
		conn, _ = pool.Acquire(ctx)
	}
}

func nilConnectionReturnsClean(ctx context.Context, pool *pgxpool.Pool) {
	conn, _ := pool.Acquire(ctx)
	if conn == nil {
		courier.Send(ctx)
		return
	}
	conn.Release()
}

func deferredResultStartsNow(ctx context.Context, pool *pgxpool.Pool) {
	defer courier.Track(ctx)()
	conn, _ := pool.Acquire(ctx)
	defer conn.Release()
	defer courier.Track(ctx)() // reported: external-call
	conn.Exec(ctx, "select 1")
}

func commitOrRollbackClean(ctx context.Context, pool *pgxpool.Pool) (err error) {
	defer courier.Send(ctx)
	tx, err := pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() {
		if err != nil {
			_ = tx.Rollback(ctx)
		} else {
			err = tx.Commit(ctx)
		}
	}()
	_, err = tx.Exec(ctx, "select 1")
	return err
}

func recoverReleasesOnlyAfterPanic(ctx context.Context, pool *pgxpool.Pool) {
	func() {
		conn, _ := pool.Acquire(ctx)
		defer func() {
			if failure := recover(); failure != nil {
				conn.Release()
			}
		}()
		conn.Exec(ctx, "select 1")
	}()
	courier.Send(ctx) // reported: external-call
}

func releasedInGoroutineClean(ctx context.Context, pool *pgxpool.Pool) {
	go func() {
		conn, err := pool.Acquire(ctx)
		if err != nil {
			return
		}
		defer conn.Release()
		conn.Exec(ctx, "select 1")
	}()
	courier.Send(ctx)
}

func releaseBeforeReturn(ctx context.Context, pool *pgxpool.Pool, flag bool) {
	conn, _ := pool.Acquire(ctx)
	if flag {
		conn.Release()
		return
	}
	courier.Send(ctx) // reported: external-call
	conn.Release()
	courier.Send(ctx)
}
