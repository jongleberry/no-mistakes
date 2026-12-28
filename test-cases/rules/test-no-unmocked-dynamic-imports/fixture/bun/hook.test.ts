import { test, beforeEach, mock } from "bun:test";
beforeEach(() => mock.module("hook", () => ({})));
test("load", () => import("hook"));
