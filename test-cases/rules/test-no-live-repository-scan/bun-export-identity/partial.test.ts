import { test } from "bun:test";
import { inventory } from "./partial";
import { relay } from "./partial-relay";
test("direct", () => inventory());
test("indirect", () => relay());
