import { test } from "@playwright/test";

declare function ambientTest(): void;
declare function ambientHook(): void;

test.beforeEach(ambientHook);
test("body-less callback declarations are skipped", ambientTest);
