import { vi } from "vitest";
vi.mock("./pollen.js", () => ({}));
export const leaves = [];
void import("./pollen.js");
