import { mock, test } from "bun:test";
function installMock() {
  mock.module("./receiver", () => ({ a: 2 }));
  return process.env.ON ? { cleanup: true } : undefined;
}
installMock()?.cleanup;
test("x", () => import("./receiver"));
