import { defineConfig } from "vitest/config";
import { moduleProjects } from "../src/by-module";
import { unreadModuleProjects } from "../src/unread-by-module";

export default defineConfig({
  test: { projects: [...moduleProjects, ...unreadModuleProjects] },
});
