import { test } from "vitest";
declare const id: string;
test("extra", () => fetch(`/extra/${id}`, { method: "HEAD" }));
