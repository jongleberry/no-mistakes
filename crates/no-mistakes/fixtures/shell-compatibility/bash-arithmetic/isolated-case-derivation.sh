#!/bin/bash
alias_name=$target
(alias_name=$other)
case "$alias_name" in
    items) unset "$target" ;;
esac
