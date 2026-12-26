import { test, vi } from "vitest";

vi.mock("#clock");
test("willow", () => import("#clock"));
