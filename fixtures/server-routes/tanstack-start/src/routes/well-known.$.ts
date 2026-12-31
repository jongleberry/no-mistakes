import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/[.]well-known/$")({
  server: {
    handlers: {
      ANY: async () => new Response("meta"),
    },
  },
});
