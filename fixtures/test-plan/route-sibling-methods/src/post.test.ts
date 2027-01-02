import { test } from "vitest";
declare const id: string;
test("save review", () => fetch(`/review/${id}`, { method: "POST" }));
