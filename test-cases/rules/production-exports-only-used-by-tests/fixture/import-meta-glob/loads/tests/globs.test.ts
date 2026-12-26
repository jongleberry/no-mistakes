import { expect, test } from "vitest";

const badges = import.meta.glob("../src/badges/*.ts", { eager: true, import: "badge" });
const widgets = import.meta.glob("../src/widgets/*.ts", { eager: true });

test("finds each file", () => {
  expect(Object.keys(badges)).toHaveLength(1);
  expect(Object.keys(widgets)).toHaveLength(1);
});
