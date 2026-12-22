import { GetItemCommand } from "@aws-sdk/client-dynamodb";
import { RemoteStore } from "@example/dispatch";

class InheritedStore extends RemoteStore {}

/** @typedef {{ send: Function }} Reader */
/** @param {Reader} api */
export async function read(direct, repo, api, makeClient, key) {
  const input = { TableName: "receipts", Key: key };
  await direct.send(new GetItemCommand(input));
  await repo.client.send(new GetItemCommand(input));
  const inherited = new InheritedStore();
  await inherited.send(new GetItemCommand(input));
  await api.send(new GetItemCommand(input));
  const remote = new RemoteStore();
  await remote.send(new GetItemCommand(input));
  const alias = remote;
  await alias.send(new GetItemCommand(input));
  const built = makeClient();
  await built.send(new GetItemCommand(input));
}
