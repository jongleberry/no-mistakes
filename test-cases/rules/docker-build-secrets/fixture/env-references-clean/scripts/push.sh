#!/usr/bin/env bash
docker build --build-arg TOKEN=${{ secrets.NPM_TOKEN }} .
