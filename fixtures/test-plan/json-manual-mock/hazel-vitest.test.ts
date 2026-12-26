import { expect, test, vi } from "vitest";
import meadow from "./meadow.json";

vi.mock("./meadow.json", () => ({ default: { region: "inline", slots: 4 } }));
test("hazel vitest explicit factory", () => expect(meadow.slots).toBe(4));
