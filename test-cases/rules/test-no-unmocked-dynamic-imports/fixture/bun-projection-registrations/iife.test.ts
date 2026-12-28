import { mock } from "bun:test";
((_x: unknown) => { mock.module("./iife", () => ({ a: 2 })); })(import("./iife"));
