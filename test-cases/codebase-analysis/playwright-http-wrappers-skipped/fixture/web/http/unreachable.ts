import { api } from "./client";

export function loadUnreachedUser(url: string) {
  return api.get({}, url);
}
