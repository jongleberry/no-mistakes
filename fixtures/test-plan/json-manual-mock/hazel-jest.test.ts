import { expect, jest, test } from "@jest/globals";
import meadow from "./meadow.json";

jest.mock("./meadow.json", () => ({ region: "inline", slots: 4 }));
test("hazel jest explicit factory", () => expect(meadow.slots).toBe(4));
