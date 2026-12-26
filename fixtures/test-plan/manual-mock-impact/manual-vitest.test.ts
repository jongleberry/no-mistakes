import { expect, test, vi } from "vitest";
import clock from "./clock";

vi.mock("./clock");
test("manual clock", () => expect(clock).toBe(5));
