#!/bin/bash
set +u
unused_items=()
called_items=()
unused_callee() { printf '%s\n' "${unused_items[@]}"; }
called_callee() { printf '%s\n' "${called_items[@]}"; }
unused_wrapper() { set -u; unused_callee; }
called_wrapper() { set -u; called_callee; }
called_wrapper
set +u
called_wrapper
