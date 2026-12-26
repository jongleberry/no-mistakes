import { test as base } from "@playwright/test";

export const bird = base.extend<{ bird: string }>({ bird: "tern" });
