import { test } from "vitest";
import { dispatch, start } from "@thistle/sprig";
function safe() { return []; }
test("callback", () => { dispatch(safe); start(); });
