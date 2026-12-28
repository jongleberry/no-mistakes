import { mock, test } from "bun:test";
declare const client: any;
function installMock() { mock.module("./key", () => ({ a: 2 })); return "key"; }
client?.config[installMock()];
test("x", () => import("./key"));
