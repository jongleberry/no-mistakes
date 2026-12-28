import { mock } from "bun:test";
import { load } from "./module-lazy";
await load(); mock.module("./module-dep", () => ({ a: 2 }));
