import { mock } from "bun:test";
import "./full";
import "./partial";
import "./promise";
mock.module("./full", () => ({ inspectTree: () => [], inventory: () => [] }));
mock.module("./partial", () => ({ count: () => 0 }));
mock.module("./promise", () => ({ inspectTree: () => [], inventory: () => Promise.resolve([]) }));
