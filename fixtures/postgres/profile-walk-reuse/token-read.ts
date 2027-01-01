import { read } from "@data-stores/psql";

export async function loadItem(id: string) {
  return read("SELECT id FROM items WHERE id = $1", [id]);
}
