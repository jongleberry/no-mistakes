import { mock } from "bun:test";
import { load } from "./returned-lazy";
function setup() { if (process.env.OFF) return; mock.module("./returned-dep", () => ({ a: 2 })); }
setup();
await load();
