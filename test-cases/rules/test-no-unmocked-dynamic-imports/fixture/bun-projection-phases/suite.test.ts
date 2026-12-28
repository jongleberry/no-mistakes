import { mock, beforeEach, describe, test } from "bun:test";
function setup() { mock.module("./suite", () => ({ a: 2 })); }
function register() { beforeEach(setup); }
test("outside", () => import("./suite"));
describe("inside", () => {
  register();
  test("inside", () => import("./suite"));
});
