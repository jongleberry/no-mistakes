import { vi } from "vitest";

vi.mock("../src/lazy", () => ({ lazy: 2 }));
