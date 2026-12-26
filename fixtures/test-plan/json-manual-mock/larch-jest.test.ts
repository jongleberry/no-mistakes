import { expect, jest, test } from "@jest/globals";
import pebble from "@catalog/pebble.json";

jest.mock("@catalog/pebble.json");
test("larch jest mapped json mock", () => expect(pebble.color).toBe("mock-gray"));
