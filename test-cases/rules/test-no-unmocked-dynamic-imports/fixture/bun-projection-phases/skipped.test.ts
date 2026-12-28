import { mock, test } from "bun:test";
declare const client: any;
function installMock() { mock.module("./skipped", () => ({ a: 2 })); return "key"; }
client?.configure(installMock());
test("x", () => import("./skipped"));
