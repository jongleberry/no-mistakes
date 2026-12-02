import { api } from "./client";

export function loadStaticUser() {
  return api.get({}, "/api/users/42");
}
