package main

import (
	"example.com/lib"
	"example.com/rootdep"
	"example.com/shared"
)

func main() {
	lib.Load()
	rootdep.Start()
	shared.Name()
}
