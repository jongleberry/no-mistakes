import { query, type QueryOptions } from "@example/db";

type ItemOptions = QueryOptions & { notify?: boolean };

export async function archiveItem(id: string, options: ItemOptions) {
  await query("UPDATE items SET archived = true WHERE id = $1", [id], options);
}

export async function lockItem(id: string, options: ItemOptions) {
  await query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id], options);
}

export async function archiveNested(id: string, input: { queryOptions: QueryOptions }) {
  await archiveItem(id, input.queryOptions);
}

export async function lockNested(id: string, input: { queryOptions: QueryOptions }) {
  await lockItem(id, { ...input.queryOptions, notify: false });
}

export async function lockNestedClient(id: string, input: { queryOptions: any }) {
  await input.queryOptions.client.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}
