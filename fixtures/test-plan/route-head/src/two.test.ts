import { test } from "vitest";
declare const id: string;
test("two", () => fetch(`/two/${id}`, { method: "HEAD" }));
