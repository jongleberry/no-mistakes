import { test } from "bun:test";
import { inventory } from "./full";
import { relay } from "./full-relay";
test("direct", () => inventory());
test("indirect", () => relay());
