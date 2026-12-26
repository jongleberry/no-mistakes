import { expect, jest, test } from "@jest/globals";
import meadow from "./meadow";

jest.mock("./meadow");
test("birch jest ts precedence", () => expect(meadow.slots).toBe(2));
