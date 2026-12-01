#!/bin/bash
set +u
after=()
before=()
wrapper() {
    'read_after'
    after=(ready)
    before=(ready)
    read_before
}
read_after() { printf '%s\n' "${after[@]}"; }
read_before() { printf '%s\n' "${before[@]}"; }
set -u
wrapper
