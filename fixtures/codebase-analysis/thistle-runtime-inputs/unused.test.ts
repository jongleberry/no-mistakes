import { test } from "vitest";
import { dispatch, quiet } from "@thistle/sprig";
function safe() { return []; }
test("callback", () => { dispatch(safe); quiet(); });
