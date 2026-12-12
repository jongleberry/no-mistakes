import { write } from "@fixture/store";

export const registry = {
  "nested.safe": async () => {},
  nested: { safe: (id: string) => write(id) },
};
