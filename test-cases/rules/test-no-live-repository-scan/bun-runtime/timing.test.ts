import { mock as replace, test } from "bun:test";
import { scan as preloaded } from "./preloaded";
import { scan as eager } from "./eager";
replace.module("./eager", () => ({ scan: () => [] }));
test("preloaded", () => preloaded());
test("only the initializer runs", () => eager());
