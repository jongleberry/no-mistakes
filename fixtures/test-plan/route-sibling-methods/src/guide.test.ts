import { test } from "vitest";
declare const id: string;
test("save guide", () => fetch(`/guide/${id}`, { method: "POST" }));
