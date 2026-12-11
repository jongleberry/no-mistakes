import { test as browser } from "@playwright/test";
import { describe, expect, it, test } from "vitest";

describe("tickets", () => {
  it("lists open tickets", () => {
    expect(listTickets("open")).toHaveLength(2);
  });
  it("lists the active tickets", () => {
    // The body has different whitespace and a comment.
    expect( listTickets("open") ).toHaveLength(2);
  });
  it("lists archived tickets", () => {
    expect(listTickets("archived")).toHaveLength(2);
  });
});

browser.describe(() => {
  browser("opens the store", () => {
    openStore();
  });
  browser("opens and saves", () => {
    openStore();
    expect(saveTicket()).toBe(true);
  });
});

test("reads an empty page", () => expect(readPage()).toEqual([]));
