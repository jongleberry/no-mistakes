import { expect, test } from "vitest";
import { dispatch } from "@thistle/sprig";
import { sweep } from "./sweep";
test("callback", () => expect(dispatch(sweep)).toBeDefined());
