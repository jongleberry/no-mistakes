import { test } from "vitest";
declare const id: string;
declare const method: string;
test("configured method", () => fetch(`/review/${id}`, { method }));
