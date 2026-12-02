#!/usr/bin/env bash
set -u
wrapper() { installer; }
installer() { nested() { :; }; }
wrapper
