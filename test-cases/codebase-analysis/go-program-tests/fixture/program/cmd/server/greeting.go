package main

import _ "embed"

//go:embed assets/greeting.txt
var message string

func greeting() string { return message }
