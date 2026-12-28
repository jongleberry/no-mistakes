import { mock } from "bun:test";
function setup(_x: unknown) { mock.module("./nested", () => ({ a: 2 })); }
function run() { setup(import("./nested")); }
run();
