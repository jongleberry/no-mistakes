import { vi } from "vitest";

vi.mock(import("./price"));
vi.doMock(import("./price"));
vi.unmock(import("./price"));
vi.doUnmock(import("./price"));
