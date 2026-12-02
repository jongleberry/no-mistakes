#!/bin/bash
set -u
items=()
other=()
expr='items[0] = 1'
case x in let|expr) : ;; esac
case x in let|other++) : ;; esac
printf '%s\n' "${items[@]}" "${other[@]}"
