#!/usr/bin/env node
// no-mistakes-disable-file test-no-duplicate-bodies: script example
import { test } from "node:test";

test("first script case", () => verifyScript());
test("second script case", () => verifyScript());
