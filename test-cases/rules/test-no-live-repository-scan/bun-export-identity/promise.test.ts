import { test } from "bun:test";
import { inventory } from "./promise";
import { relay } from "./promise-relay";
test("direct", () => inventory());
test("indirect", () => relay());
