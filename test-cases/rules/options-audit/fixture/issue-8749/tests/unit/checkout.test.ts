import { setupServer } from "msw/node";
import { expect, test } from "vitest";
import { total } from "../../src/a";

const server = setupServer();

test("adds the order total", () => {
  server.listen();
  expect(total).toBe(1);
});
