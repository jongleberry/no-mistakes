import { mock } from "bun:test";
import "./init-lazy";
mock.module("./init-dep", () => ({ a: 2 }));
