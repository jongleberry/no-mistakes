import { mock, test, beforeAll, describe } from "bun:test";
const setup = () => { mock.module("./named-suite", () => ({ a: 2 })); };
describe("inner", () => { beforeAll(setup); test("x", () => import("./named-suite")); });
test("outside", () => import("./named-suite"));
