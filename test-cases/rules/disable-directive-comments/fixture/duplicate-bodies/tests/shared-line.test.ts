import { expect, test } from "vitest";
import { listTickets } from "../src/tickets"; // no-mistakes-disable-next-line test-no-duplicate-bodies: shares its line
test("lists late tickets", () => {
  expect(listTickets("late")).toHaveLength(2);
});
