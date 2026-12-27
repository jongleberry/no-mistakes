import { test } from "vitest";
import { forward } from "@thistle/sprig";
import { harmless } from "./safe";
test("redirect", () => forward(harmless));
