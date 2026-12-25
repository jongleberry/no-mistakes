package driver

import (
	"context"

	"github.com/jackc/pgx/v5/pgxpool"
)

type Cache struct {
	pool *pgxpool.Pool
}

type Limits struct {
	pool interface { // no database pool
		Acquire(ctx context.Context) (int, error)
	}
}

// Nothing shows whether a new variable with a value has the pool of the one it hides. In each
// function down to Received, the second call on the inner s is reported as unproven.

func Assigned(ctx context.Context, cache *pgxpool.Pool, pick func() *Limits, ready bool) {
	s := &Cache{pool: cache}
	if ready {
		s := pick()
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
	_ = s
}

func Declared(ctx context.Context, s *Cache, pick func() *Limits) {
	{
		var s = pick()
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func SecondName(ctx context.Context, s *Cache, open func() (string, *Limits)) {
	{
		_, s := open()
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func Together(ctx context.Context, s *Cache, pick func() *Limits) {
	{
		name, s := "a", pick()
		_ = name
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func Received(ctx context.Context, s *Cache, stores chan *Limits) {
	select {
	case s := <-stores:
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}
}

func Deferred(ctx context.Context, s *Cache, pick func() *Limits) { // quiet: the type is shown
	defer func(s *Limits) {
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}(pick())
}

// Kept takes two connections from one pool: a copy and a declared type show the field.
func Kept(ctx context.Context, s *Cache, build func() *Cache) {
	{
		s := s
		one, _ := s.pool.Acquire(ctx)
		defer one.Release()
		two, _ := s.pool.Acquire(ctx)
		defer two.Release()
	}
	{
		var s *Cache = build()
		one, _ := s.pool.Acquire(ctx)
		defer one.Release()
		two, _ := s.pool.Acquire(ctx)
		defer two.Release()
	}
	defer func(s *Cache) {
		one, _ := s.pool.Acquire(ctx)
		defer one.Release()
		two, _ := s.pool.Acquire(ctx)
		defer two.Release()
	}(build())
}

// Save is reported: the argument of the deferred function has the pool that is held, and the query
// runs before the release.
func Save(ctx context.Context, s *Cache) {
	conn, _ := s.pool.Acquire(ctx)
	defer conn.Release()
	defer func(s *Cache) {
		_, _ = s.pool.Exec(ctx, "SELECT 1")
	}(s)
}

var app *Cache

func flush(ctx context.Context) {
	defer func(s *Cache) {
		_, _ = s.pool.Exec(ctx, "SELECT 1")
	}(app)
}

// Close is reported at the call: flush queries the pool of app.
func Close(ctx context.Context) {
	conn, _ := app.pool.Acquire(ctx)
	defer conn.Release()
	flush(ctx)
}

func (s *Cache) traced() *Cache { return &Cache{pool: s.pool} }

func query(ctx context.Context, pool *pgxpool.Pool) { _, _ = pool.Exec(ctx, "SELECT 1") }

func queryNew(ctx context.Context) {
	app := app.traced()
	_, _ = app.pool.Exec(ctx, "SELECT 1")
}

func passNew(ctx context.Context) {
	app := app.traced()
	query(ctx, app.pool)
}

func acquireNew(ctx context.Context) {
	app := app.traced()
	conn, _ := app.pool.Acquire(ctx)
	conn.Release()
}

func copyNew(ctx context.Context) {
	app := app.traced()
	other := app
	_, _ = other.pool.Exec(ctx, "SELECT 1")
}

func deferNew(ctx context.Context) {
	app := app.traced()
	defer func() { _, _ = app.pool.Exec(ctx, "SELECT 1") }()
}

func passTwice(ctx context.Context) { passNew(ctx) }

// Traced is reported as unproven at each call after its checkout, because each may use the pool
// that is held.
func Traced(ctx context.Context, log func(*pgxpool.Pool)) {
	conn, _ := app.pool.Acquire(ctx)
	defer conn.Release()
	queryNew(ctx)
	passNew(ctx)
	acquireNew(ctx)
	copyNew(ctx)
	deferNew(ctx)
	passTwice(ctx)
	{
		app := app.traced()
		query(ctx, app.pool)
		log(app.pool)
	}
}

// Untraced is quiet: it holds nothing at the calls.
func Untraced(ctx context.Context) {
	queryNew(ctx)
	acquireNew(ctx)
	app := app.traced()
	query(ctx, app.pool)
}

// OtherPool is quiet: the pool of the hidden variable is not the one that is held.
func OtherPool(ctx context.Context, open func() (string, *pgxpool.Pool)) {
	reports, _ := pgxpool.New(ctx, "reports")
	orders, _ := pgxpool.New(ctx, "orders")
	conn, _ := reports.Acquire(ctx)
	defer conn.Release()
	{
		_, orders := open()
		_, _ = orders.Exec(ctx, "SELECT 1")
	}
	orders.Close()
}

type Slots struct{ free int }

func (s *Slots) Acquire(ctx context.Context) (int, error) { return s.free, ctx.Err() }

type Queue struct {
	pool *Slots
}

// Literals is quiet: the type of each parameter shows that its field is no database pool.
func Literals(ctx context.Context, s *Cache, pick func() *Queue, both func() (int, *Queue)) {
	go func(s *Queue) {
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}(pick())
	func(s *Queue) {
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}(pick())
	func(_ int, s *Queue) {
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}(both())
}

// LimitsParameter and LimitsLiteral are both reported as unproven at each call: an interface
// without a name does not show whether it is a pool.
func LimitsParameter(ctx context.Context, s *Limits) {
	_, _ = s.pool.Acquire(ctx)
	_, _ = s.pool.Acquire(ctx)
}

func LimitsLiteral(ctx context.Context, s *Cache, pick func() *Limits) {
	go func(s *Limits) {
		_, _ = s.pool.Acquire(ctx)
		_, _ = s.pool.Acquire(ctx)
	}(pick())
}

// KeptLiterals takes two connections from one pool in each literal.
func KeptLiterals(ctx context.Context, s *Cache, build func() *Cache, open func() *pgxpool.Pool) {
	go func(s *Cache) {
		one, _ := s.pool.Acquire(ctx)
		defer one.Release()
		two, _ := s.pool.Acquire(ctx)
		defer two.Release()
	}(build())
	func(cache *Cache) {
		one, _ := cache.pool.Acquire(ctx)
		defer one.Release()
		two, _ := cache.pool.Acquire(ctx)
		defer two.Release()
	}(s)
	go func(pool *pgxpool.Pool) {
		one, _ := pool.Acquire(ctx)
		defer one.Release()
		two, _ := pool.Acquire(ctx)
		defer two.Release()
	}(open())
}

// PassedPool is reported at the first literal only: the second one queries orders, because an
// argument does not see the parameters.
func PassedPool(ctx context.Context) {
	reports, _ := pgxpool.New(ctx, "reports")
	orders, _ := pgxpool.New(ctx, "orders")
	conn, _ := reports.Acquire(ctx)
	defer conn.Release()
	func(pool *pgxpool.Pool) {
		_, _ = pool.Exec(ctx, "SELECT 1")
	}(reports)
	func(orders, pool *pgxpool.Pool) {
		_, _ = pool.Exec(ctx, "SELECT 1")
	}(reports, orders)
}

// PassedConn is quiet: the literal releases the connection that it gets.
func PassedConn(ctx context.Context, s *Cache) {
	conn, _ := s.pool.Acquire(ctx)
	func(held *pgxpool.Conn) { held.Release() }(conn)
	_, _ = s.pool.Exec(ctx, "SELECT 1")
}

// DeferredNew is reported as unproven: the pool of c may be the one that is held.
func DeferredNew(ctx context.Context, s *Cache, build func() *Cache) {
	conn, _ := s.pool.Acquire(ctx)
	defer conn.Release()
	defer func(c *Cache) {
		_, _ = c.pool.Exec(ctx, "SELECT 1")
	}(build())
}

// PassedFields is reported as unproven twice: the names of the parameters change nothing.
func PassedFields(ctx context.Context, reports, orders *Cache) {
	conn, _ := reports.pool.Acquire(ctx)
	defer conn.Release()
	func(first, second *Cache) {
		_, _ = second.pool.Exec(ctx, "SELECT 1")
	}(reports, orders)
	func(orders, second *Cache) {
		_, _ = second.pool.Exec(ctx, "SELECT 1")
	}(reports, orders)
}

// CommentedParameter is quiet: a comment takes no argument.
func CommentedParameter(ctx context.Context, s *Cache) {
	conn, _ := s.pool.Acquire(ctx)
	func(
		// The connection to release.
		held *pgxpool.Conn,
	) {
		held.Release()
	}(conn)
	_, _ = s.pool.Exec(ctx, "SELECT 1")
}
