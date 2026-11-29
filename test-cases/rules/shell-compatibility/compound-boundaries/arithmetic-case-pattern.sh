#!/bin/bash
set -u
items=()
expr='items[0] = 1'
case x in "$((expr))") : ;; esac
printf '%s\n' "${items[@]}"
items=()
case x in probe="${items[@]}"|"$((expr))") : ;; esac
items=()
case x in *|"$((expr))") : ;; esac
printf '%s\n' "${items[@]}"
