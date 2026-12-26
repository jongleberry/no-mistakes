import { test, vi } from "vitest";

vi.mock("#clock", () => ({ default: 3 }));
test("oak", () => import("#clock"));
