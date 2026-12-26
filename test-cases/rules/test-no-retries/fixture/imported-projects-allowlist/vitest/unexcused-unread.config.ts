import { defineConfig } from "vitest/config";
import { unreadUnexcusedProjects } from "../src/unread-unexcused";

export default defineConfig({
  test: { projects: [...unreadUnexcusedProjects] },
});
