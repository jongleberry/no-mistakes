import { test } from "@playwright/test";

declare function ambientTest(): void;

test("body-less callback declarations are skipped", ambientTest);
