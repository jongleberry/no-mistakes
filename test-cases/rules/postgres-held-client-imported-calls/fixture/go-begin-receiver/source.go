package store

import "database/sql"

// The concrete receiver is unknown at the call site.
type source interface {
	Begin() *sql.DB
}
