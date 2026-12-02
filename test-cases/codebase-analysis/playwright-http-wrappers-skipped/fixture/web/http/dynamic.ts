import { api } from "./client";

export async function loadUser(id: string, url: string, args: [object], method: "get") {
  await api["get"]({}, `/api/users/${id}`);
  await api.get({}, url);
  await api.get(...args, "/api/users/42");
  await api.get({}, new URL("https://example.test/api/users/42"));
  await api.get({}, "https://example.test/api/users/42");
  await api.get({}, "//example.test/api/users/42");
  await api.get({}, "api/users/42");
  await api.get({}, ...[url]);
  await api.get({});
  await api[method]({}, url);
  await api.post({}, url);
  await fetch(url);
}

export function loadFromShadowedClient(api: { get(options: object, url: string): unknown }, url: string) {
  return api["get"]({}, url);
}
