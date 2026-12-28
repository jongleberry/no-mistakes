import { mock } from "bun:test";
function setup(_x: unknown) { mock.module("./argument", () => ({ a: 2 })); }
setup(import("./argument"));
