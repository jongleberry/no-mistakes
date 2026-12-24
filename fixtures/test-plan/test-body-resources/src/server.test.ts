import { expect, test } from "vitest";
import { server } from "./server";

test("server is created", () => {
  expect(server.listening).toBe(false);
});
