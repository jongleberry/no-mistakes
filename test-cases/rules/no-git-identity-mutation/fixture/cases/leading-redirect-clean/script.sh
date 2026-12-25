#!/usr/bin/env bash
>log git config --get user.name
2>/dev/null git -C . config user.email
