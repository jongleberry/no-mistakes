import { vi, test, expect } from "vitest";
import { load } from "./lazy";
vi.mock("./dep", () => ({ a: 2 }));
test("m", async () => expect((await load()).a).toBe(2));
