#!/usr/bin/env bash
docker build --build-arg SENTRY_AUTH_TOKEN="$SENTRY_AUTH_TOKEN" .
