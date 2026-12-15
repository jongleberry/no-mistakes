import { write } from "@fixture/store";

export const exportedRegistry = {
  clean: async (_id: string) => {},
  dirty: (id: string) => write(id),
};
