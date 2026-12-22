package orders

// Cleanup matrix for Go (defer in function and closure, direct and helper).
//
// | Form          | Way out      | Direct | Helper |
// |---------------|--------------|--------|--------|
// | defer (func)  | fall-through | tested | tested |
// | defer (func)  | return       | tested | tested |
// | defer (block) | return       | tested | tested |

import (
	"context"
	"example.invalid/courier"
	"github.com/jackc/pgx/v5/pgxpool"
)

func helperDeferReturnReleases(ctx context.Context, a *pgxpool.Pool, b *pgxpool.Pool, flag bool) {
	func() {
		conn, _ := a.Acquire(ctx)
		defer conn.Release()
		if flag {
			return
		}
	}()
	b.Exec(ctx, "select 1")
}

func directDeferReturnClean(ctx context.Context, pool *pgxpool.Pool, flag bool) {
	func() {
		conn, _ := pool.Acquire(ctx)
		defer conn.Release()
		if flag {
			return
		}
	}()
	courier.Send(ctx)

	helperDeferReturnReleases(ctx, pool, pool, flag)
}
