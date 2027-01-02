import { createFileRoute } from "@tanstack/react-router";

const handle = async () => new Response("item");

export const Route = createFileRoute("/_authed/api/items/$id")({
  server: {
    handlers: {
      GET: handle,
      DELETE: handle,
    },
  },
});
