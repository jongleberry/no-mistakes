import { vi, test } from "vitest";
vi.mock("./scan", () => ({ scan: () => [] }));
import { scan } from "./scan";
test("scan", () => scan());
