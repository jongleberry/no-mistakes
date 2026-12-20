package dup_test

import "testing"

func TestFirst(t *testing.T) {
	a := 1
	b := a + 2
	if b != 3 {
		t.Fatal("bad")
	}
}

func TestSecond(t *testing.T) {
	a := 1
	b := a + 2
	if b != 3 {
		t.Fatal("bad")
	}
}

func helper(t *testing.T) {
	a := 1
	b := a + 2
	if b != 3 {
		t.Fatal("bad")
	}
}
