import { defineWorkspace } from "vitest/config";

export default defineWorkspace(["packages/*", { test: { name: "unit", retry: 2 } }]);
