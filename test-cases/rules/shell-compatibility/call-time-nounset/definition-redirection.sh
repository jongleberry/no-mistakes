#!/bin/bash
set +u
called_input=()
unused_input=()
read_called() { :; } <<< "${called_input[@]}"
read_unused() { :; } <<< "${unused_input[@]}"
set -u
read_called
