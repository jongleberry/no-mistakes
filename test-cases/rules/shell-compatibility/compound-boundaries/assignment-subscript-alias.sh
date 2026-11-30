#!/usr/bin/env bash
set -u
items=()
expr='items[0]=1'
sink[expr]=x copy=("${items[@]}")
