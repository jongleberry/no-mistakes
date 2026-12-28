import { mock } from "bun:test";
if (process.env.ON) { mock.module("./optional-dep", () => ({ a: 2 })); }
