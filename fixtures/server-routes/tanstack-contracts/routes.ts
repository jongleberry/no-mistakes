import { createFileRoute } from "@tanstack/react-router";
import { createServerFileRoute } from "@tanstack/react-start/server";

const methods = {
  GET({ request }) {
    return new URL(request.url).searchParams.get("page");
  },
};

export const Route = createFileRoute("/api/query")({
  server: { handlers: ({ createHandlers }) => createHandlers({ ...methods }) },
});

export const Legacy = createServerFileRoute("/api/search").methods({
  GET: {
    middleware: [],
    handler: ({ request }) => new URL(request.url).searchParams.get("term"),
  },
});

const wrapped = {
  handler({ request }) {
    return new URL(request.url).searchParams.get("filter");
  },
};

export const Wrapped = createFileRoute("/api/wrapped")({
  server: { handlers: { GET: { ...wrapped, middleware: [] } } },
});
