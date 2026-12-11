import { test } from "vitest";

test("measures a circle", () => measureCircle());
// no-mistakes-disable-next-line test-no-duplicate-bodies -- repeated for the TypeScript fixture
test("repeats the circle measurement", () => measureCircle());
