import { expect } from "vitest";

declare const adapter: { querySelector(selector: string): HTMLElement | undefined };

expect(adapter.querySelector("img")).toBeDefined();
