import { getClient, type DbClient } from "@example/db";
import { otherGetClient, type OtherClient } from "@example/other";

export async function runFactoryMembers() {
  const client = getClient();
  await client.query("SELECT id FROM factory_query_items");
  await client("SELECT id FROM factory_direct_orders");
  await client.read("SELECT id FROM factory_read_ignored");
  await client.runCustom("SELECT id FROM factory_custom_ignored");

  const fake = otherGetClient();
  await fake.query("SELECT id FROM ghost_factory_query");
  await fake("SELECT id FROM ghost_factory_direct");
}

export async function runTypedMembers(tx: DbClient) {
  await tx.query("SELECT id FROM typed_query_accounts");
  await tx("SELECT id FROM typed_direct_events");
  await tx.read("SELECT id FROM typed_read_ignored");
  await tx.runCustom("SELECT id FROM typed_custom_ignored");
}

export async function runFakeTypedMembers(tx: OtherClient) {
  await tx.query("SELECT id FROM ghost_typed_query");
  await tx("SELECT id FROM ghost_typed_direct");
}
