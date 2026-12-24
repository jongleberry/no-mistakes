package store

import (
	"example.invalid/shop/config"
	"github.com/jackc/pgx/v5/pgxpool"
)

type App struct {
	pool *pgxpool.Pool
	name string
}

var app *App

var fallback = &App{name: "fallback"}

var backup *pgxpool.Pool = config.Backup

func (a *App) named(name string) (*App, error) {
	return &App{pool: a.pool, name: name}, nil
}
