export interface Reader {
  read(text: string): Promise<unknown>;
}

export function accounts(client: Reader) {
  return client.read("SELECT id FROM accounts");
}
