import { mock, test } from "bun:test";
let x: unknown = true;
x ||= mock.module("./logical", () => ({ a: 2 }));
test("x", () => import("./logical"));
