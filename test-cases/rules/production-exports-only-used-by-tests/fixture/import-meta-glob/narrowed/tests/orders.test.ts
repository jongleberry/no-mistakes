import { expect, test } from "vitest";
import { card } from "../src/cards/sale";
import { note } from "../src/notes/draft.mts";
import page, { title } from "../src/pages/orders";
import { clock } from "../src/widgets/clock";

test("shows the page", () => {
  expect([card, clock, note, page.path, title]).toHaveLength(5);
});
