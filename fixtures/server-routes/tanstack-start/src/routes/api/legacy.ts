import { createServerFileRoute } from "@tanstack/react-start/server";

export const Route = createServerFileRoute("/api/legacy").methods({
  PUT: async () => new Response("updated"),
});
