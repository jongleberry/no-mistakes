import { test } from "vitest";

export const settings = { maxWorkers: 2 };

test("measures a rectangle", () => measureRectangle());
// no-mistakes-disable-next-line test-no-duplicate-bodies -- repeated for the settings helper fixture
test("repeats the rectangle measurement", () => measureRectangle());
