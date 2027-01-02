import { test } from "vitest";
declare const tail: string;
test("request", () => fetch(`/review/${tail}.md`));
