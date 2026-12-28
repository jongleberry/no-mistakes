import { describe, mock } from "bun:test";
import { load } from "./collection-lazy";
describe("suite", () => { mock.module("./collection-dep", () => ({ a: 2 })); });
await load();
