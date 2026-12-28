import { mock, beforeAll, test } from "bun:test";
function setup() { mock.module("./repeated", () => ({ a: 2 })); }
function load() { return import("./repeated"); }
function registerMock() { beforeAll(setup); }
function register() {
  registerMock();
  beforeAll(load);
  registerMock();
}
register();
test("x", () => {});
