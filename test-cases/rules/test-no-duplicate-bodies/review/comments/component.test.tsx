import { test } from "vitest";

const label = <span>Don't retry</span>;
// no-mistakes-disable-next-line test-no-duplicate-bodies: intentional JSX comparison case
test("intentional JSX case", () => verifyLabel(label));
test("first JSX case", () => verifyLabel(label));
test("second JSX case", () => verifyLabel(label));
