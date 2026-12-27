import { expect, test } from "vitest";
import { enumerate, dispatch } from "@thistle/sprig";
test("load", () => expect([enumerate, dispatch]).toHaveLength(2));
