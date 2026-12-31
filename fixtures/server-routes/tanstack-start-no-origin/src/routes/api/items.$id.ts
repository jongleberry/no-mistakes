import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/api/items/$id")({
  server: {
    handlers: {
      GET: async () => new Response("item"),
      POST: async () => new Response("created"),
    },
  },
});
