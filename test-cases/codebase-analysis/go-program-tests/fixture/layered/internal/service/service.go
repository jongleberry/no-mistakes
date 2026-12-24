package service

import "example.com/layered/internal/store"

func Total() int { return double(store.Load()) }

func double(count int) int { return count * 2 }
