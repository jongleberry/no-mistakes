import { expect, test } from "vitest";
import clock from "./clock";

test("real clock", () => expect(clock).toBe(0));
