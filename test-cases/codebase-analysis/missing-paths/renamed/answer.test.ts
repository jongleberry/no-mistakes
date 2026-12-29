import { expect, test } from "vitest";
import { answer } from "./new";

test("answer", () => expect(answer).toBe(42));
