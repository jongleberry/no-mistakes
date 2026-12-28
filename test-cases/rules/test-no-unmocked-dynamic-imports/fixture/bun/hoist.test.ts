import { vi } from "bun:test";
await import("hoisted");
vi.mock("hoisted", () => ({}));
