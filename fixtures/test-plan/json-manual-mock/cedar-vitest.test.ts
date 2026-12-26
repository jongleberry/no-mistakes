import { expect, test } from "vitest";
import meadow from "./meadow.json";

test("cedar vitest control", () => expect(meadow.slots).toBe(3));
