import { expect, test, vi } from "vitest";
import meadow from "./meadow.json";

vi.mock("./meadow.json");
test("alder vitest json mock", () => expect(meadow.slots).toBe(9));
