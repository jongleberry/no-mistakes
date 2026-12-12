import { test } from "@playwright/test";
import { test as nodeTest } from "node:test";

function northCallback() { north(); }
const southCallback = () => south();
const options = {};

nodeTest("north", northCallback, () => ignored());
nodeTest("south", southCallback, () => ignored());
test("north", northCallback, () => unused());
test("south", southCallback, () => unused());

nodeTest("east", options, () => shared());
test("west", options, () => shared());

let changing = {};
changing = northCallback;
const { callback } = { callback: southCallback };
nodeTest("mutable", changing, () => shared());
test("destructured", callback, () => shared());
test("dynamic", choose(), () => shared());
