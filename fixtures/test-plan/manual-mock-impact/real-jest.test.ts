import { expect, test } from "@jest/globals";
import clock from "./clock";

test("real clock", () => expect(clock).toBe(0));
