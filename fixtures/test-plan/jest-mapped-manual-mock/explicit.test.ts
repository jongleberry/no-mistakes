import { expect, jest, test } from "@jest/globals";
import clock from "@src/clock";

jest.mock("@src/clock", () => ({ default: 2 }));
test("explicit factory", () => expect(clock).toBe(2));
