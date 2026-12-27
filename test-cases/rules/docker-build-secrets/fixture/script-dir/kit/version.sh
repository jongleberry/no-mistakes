#!/usr/bin/env bash
newer_than() { (( 10#$1 > 10#$2 )); }
decimal() {
    local value
    value=$((10#$1))
    printf '%d\n' "$value"
}
