#!/bin/bash
set -u
op=-e
items=()
if [ "$op" marker ]; then items=(x); fi
touch marker
if [ "$op" marker ]; then : "${items[@]}"; fi
negated=()
if [ ! "$op" marker ]; then negated=(ready); fi
if [ ! "$op" marker ]; then : "${negated[@]}"; fi
