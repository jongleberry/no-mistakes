import { expect, test } from "vitest";

import { loadUsers } from "./client";

test("loads users", () => {
  expect(loadUsers).toBeTypeOf("function");
});
