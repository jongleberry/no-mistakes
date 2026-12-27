import { expect, test } from "vitest";
import { enumerate, dispatch } from "@thistle/sprig";
function safe() { return []; }
test("redirect", () => {
  expect(enumerate(safe)).toEqual([]);
  expect(dispatch(safe)).toEqual([]);
});
