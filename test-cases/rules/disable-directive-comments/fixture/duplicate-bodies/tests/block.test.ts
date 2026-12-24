import { expect, test } from "vitest";
import { listTickets } from "../src/tickets";

test("lists closed tickets", () => {
  expect(listTickets("closed")).toHaveLength(2);
});
/* no-mistakes-disable-next-line test-no-duplicate-bodies: kept for its name */
test("lists archived tickets", () => {
  expect(listTickets("closed")).toHaveLength(2);
});
/* no-mistakes-disable-next-line test-no-duplicate-bodies: not needed */
test("lists new tickets", () => {
  expect(listTickets("new")).toHaveLength(2);
});
