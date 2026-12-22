import { API_HOST } from "./shared-hosts";

export function run(id: string) {
  void fetch(API_HOST);
  void fetch(`${API_HOST}/items/${id}`);
}
