import { createFileRoute } from "@tanstack/react-router";

declare function buildHandlers(): object;

export const Route = createFileRoute("/api/unknown")({
  server: { handlers: buildHandlers() },
});
