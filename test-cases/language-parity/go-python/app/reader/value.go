package reader

import "example.invalid/app/contract"

func Value(r contract.Reader) int { return r.Read() }
