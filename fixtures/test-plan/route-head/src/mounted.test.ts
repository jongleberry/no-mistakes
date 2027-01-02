import { test } from "vitest";
declare const id: string;
test("mounted", () => fetch(`/api/extra/${id}`, { method: "HEAD" }));
