import createApp = require("@example/server");
import db = require("@example/db");

type Table = Record<string, (id: string) => unknown>;

const app: Table = createApp();
const member = { item: db.read };

export function importEquals(ids: string[], kind: "item") {
  for (const id of ids) {
    app[kind](id);
    member[kind](id); // reported
  }
}
