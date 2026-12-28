import { expect, mock, test } from "bun:test";
import { load } from "./setup-control-lazy";
function setup() { mock.module("./setup-control-dep", () => ({ a: 2 })); }
test("load", async () => expect((await load()).a).toBe(1));
