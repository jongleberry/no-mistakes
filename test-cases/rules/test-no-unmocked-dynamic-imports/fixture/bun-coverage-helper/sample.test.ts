import { test } from "bun:test";
import "./early";
import "./setup";
import "./late";
test("covered", () => import("./a"));
test("conditional", () => import("./conditional"));
