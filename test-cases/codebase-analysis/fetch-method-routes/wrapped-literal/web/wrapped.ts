declare const client: { get(url: string): Promise<Response> };

export function wrappedCalls() {
  fetch(("/api/widgets"));
  fetch("/api/widgets" as const);
  return client.get("/api/widgets" satisfies string);
}
