#!/bin/bash
set -u
retested=()
test_write='retested[0] = 1'
case 1 in
    *) : ;;&
    "$((test_write))") printf '%s\n' "${retested[@]}" ;;
esac
skipped=()
skip_write='skipped[0] = 1'
case 1 in
    *) : ;&
    "$((skip_write))") printf '%s\n' "${skipped[@]}" ;;
esac
