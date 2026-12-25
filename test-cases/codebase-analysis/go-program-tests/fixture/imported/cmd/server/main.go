package main

import (
	"fmt"

	"example.com/imported/internal/price"
	"example.com/imported/internal/stock"
)

func main() { fmt.Println(price.Total(stock.Count())) }
