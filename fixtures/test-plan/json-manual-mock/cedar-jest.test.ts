import { expect, test } from "@jest/globals";
import meadow from "./meadow.json";

test("cedar jest control", () => expect(meadow.slots).toBe(3));
