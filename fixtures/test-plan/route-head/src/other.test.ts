import { test } from "vitest";
declare const id: string;
test("other", () => fetch(`/other/${id}`, { method: "HEAD" }));
