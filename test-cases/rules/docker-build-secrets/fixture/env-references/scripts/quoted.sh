#!/usr/bin/env bash
docker build --build-arg "TOKEN=$REGISTRY_KEY" .
