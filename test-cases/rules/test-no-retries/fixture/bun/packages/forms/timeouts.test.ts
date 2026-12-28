import { it, test } from "bun:test";
import { callback } from "./callback";

test("test numeric timeout", () => {}, 5000);
it("it numeric timeout", () => {}, 5000);
test("test object timeout", () => {}, { timeout: 5000 });
it("it object timeout", () => {}, { timeout: 5000 });
test("test options-first timeout", { timeout: 5000 }, () => {});
it("it options-first timeout", { timeout: 5000 }, () => {});
test("test options-first override", { retry: 0, timeout: 5000 }, () => {});
it("it options-first override", { retry: 0, timeout: 5000 }, () => {});
test("test timeout override", () => {}, { timeout: 5000, retry: 0 });
it("it timeout override", () => {}, { timeout: 5000, retry: 0 });
test("test imported callback numeric timeout", callback, 5000);
it("it imported callback numeric timeout", callback, 5000);
test("test imported callback override", callback, { retry: 0 });
it("it imported callback override", callback, { retry: 0 });
