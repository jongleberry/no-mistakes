import { expect, jest, test } from "@jest/globals";
import meadow from "./meadow.json";

jest.mock("./meadow.json");
test("alder jest json mock", () => expect(meadow.slots).toBe(9));
