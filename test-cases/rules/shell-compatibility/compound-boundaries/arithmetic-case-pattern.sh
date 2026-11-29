#!/bin/bash
set -u
items=()
expr='items[0] = 1'
case x in "$((expr))") : ;; esac
printf '%s\n' "${items[@]}"
