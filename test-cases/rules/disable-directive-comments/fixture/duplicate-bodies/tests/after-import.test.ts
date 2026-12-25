import { expect, test } from "vitest";
import { listTickets } from "../src/tickets";
// no-mistakes-disable-file test-no-duplicate-bodies: too late

test("lists open tickets", () => {
  expect(listTickets("open")).toHaveLength(2);
});
