package main

import "fmt"

type Store interface{ Load() string }

func describe(store Store) string { return store.Load() }

func main() { fmt.Println("ready") }
