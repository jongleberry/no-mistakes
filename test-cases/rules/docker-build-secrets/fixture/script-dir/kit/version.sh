#!/usr/bin/env bash
newer_than() { (( 10#$1 > 10#$2 )); }
decimal() {
    local value
    value=$((10#$1))
    printf '%d\n' "$value"
}
for (( i=10#$1; i<10; i++ )); do
    echo "$i"
done
docker build --build-arg DEMO_KEY=placeholder .
