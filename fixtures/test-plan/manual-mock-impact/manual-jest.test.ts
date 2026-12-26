import { expect, jest, test } from "@jest/globals";
import clock from "./clock";

jest.mock("./clock");
test("manual clock", () => expect(clock).toBe(5));
