import { expect, mock, test } from "bun:test";
import { load } from "./setup-lazy";
function setup() { mock.module("./setup-dep", () => ({ a: 2 })); }
setup();
test("load", async () => expect((await load()).a).toBe(2));
