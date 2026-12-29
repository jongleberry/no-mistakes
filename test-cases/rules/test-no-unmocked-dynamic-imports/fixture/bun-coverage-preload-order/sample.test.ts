import { test } from "bun:test";
import "./early";
test("later", () => import("./dep"));
