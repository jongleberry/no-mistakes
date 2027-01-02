import { test } from "vitest";
declare const id: string;
test("only", () => fetch(`/only/${id}`, { method: "HEAD" }));
