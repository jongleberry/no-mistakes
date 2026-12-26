import { expect, test, vi } from "vitest";
import clock from "./clock";

vi.mock("./clock", () => ({ default: 3 }));
test("local factory", () => expect(clock).toBe(3));
