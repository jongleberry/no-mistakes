package orders

import (
	"context"
	"database/sql"
	"example.invalid/courier"
)

type statements struct {
	insert *sql.Stmt
	byName map[string]*sql.Stmt
}

// A statement bound to a transaction runs on the connection that the transaction holds.
func transactionStatementClean(ctx context.Context, db *sql.DB, insert *sql.Stmt) error {
	tx, err := db.BeginTx(ctx, nil)
	if err != nil {
		return err
	}
	defer tx.Rollback()
	if _, err := tx.StmtContext(ctx, insert).ExecContext(ctx, 1); err != nil {
		return err
	}
	return tx.Commit()
}

func transactionStatementShortFormClean(db *sql.DB, insert *sql.Stmt) error {
	tx, err := db.Begin()
	if err != nil {
		return err
	}
	defer tx.Rollback()
	if _, err := tx.Stmt(insert).Exec(1); err != nil {
		return err
	}
	return tx.Commit()
}

func transactionStatementRowClean(ctx context.Context, db *sql.DB, find *sql.Stmt, id int) (int, error) {
	tx, err := db.BeginTx(ctx, nil)
	if err != nil {
		return 0, err
	}
	defer tx.Rollback()
	var total int
	if err := tx.StmtContext(ctx, find).QueryRowContext(ctx, id).Scan(&total); err != nil {
		return 0, err
	}
	return total, tx.Commit()
}

func storedStatementsClean(ctx context.Context, db *sql.DB, prepared []*sql.Stmt, s *statements) {
	conn, _ := db.Conn(ctx)
	defer conn.Close()
	prepared[0].ExecContext(ctx, 1)
	s.byName["insert"].ExecContext(ctx, 1)
}

func queryOutsideTransaction(ctx context.Context, db *sql.DB, insert *sql.Stmt) error {
	tx, err := db.BeginTx(ctx, nil)
	if err != nil {
		return err
	}
	defer tx.Rollback()
	tx.StmtContext(ctx, insert).ExecContext(ctx, 1)
	db.ExecContext(ctx, "select 1") // reported: held-pool-query
	courier.Send(ctx)               // reported: external-call
	return tx.Commit()
}
