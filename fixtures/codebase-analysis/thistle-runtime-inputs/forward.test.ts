import { test } from "vitest";
import { forward } from "@thistle/sprig";
import { sweep } from "./sweep";
test("redirect", () => forward(sweep));
