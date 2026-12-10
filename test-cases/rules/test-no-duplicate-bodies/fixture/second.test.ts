import { expect, test as check } from "vitest";

check("starts with an empty page", () => expect(readPage()).toEqual([]));

test.describe("another store", () => {
  test("opens and exports", () => {
    openStore();
    exportTicket();
  });
});
