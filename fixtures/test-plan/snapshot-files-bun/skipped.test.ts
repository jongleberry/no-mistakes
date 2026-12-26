import { expect, test } from "bun:test";

test("skipped", () => expect(1).toMatchSnapshot());
