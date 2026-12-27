import { mock } from "bun:test";
import { load } from "./guard-lazy";
if (process.env.ON) { mock.module("./guard-dep", () => ({ a: 2 })); }
await load();
