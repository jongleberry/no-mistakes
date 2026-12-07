import { write } from "@app/db";

const queries = {
  run() {
    return "SELECT 1";
  },
};
Object.assign(queries, { run: () => "SELECT 2" });
write(queries.run()); // replaced-object-method
