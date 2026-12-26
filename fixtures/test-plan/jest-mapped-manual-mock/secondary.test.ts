import { expect, jest, test } from "@jest/globals";
import clock from "@src/clock";

jest.mock("@src/clock");
test("secondary mock", () => expect(clock).toBe(4));
