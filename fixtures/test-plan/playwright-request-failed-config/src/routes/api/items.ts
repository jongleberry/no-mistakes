import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/api/items")({
  server: { handlers: { GET: async () => new Response("items") } },
});
