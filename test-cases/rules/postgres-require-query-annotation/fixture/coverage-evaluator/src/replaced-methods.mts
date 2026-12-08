import { write } from "@app/db";

const queries = {
  run() {
    return "SELECT 1";
  },
};
Object.assign(queries, { run: () => "SELECT 2" });
write(queries.run()); // replaced-object-method

const replace = Object.assign;
const inFlight = {
  run() {
    return "SELECT 1";
  },
};
const box = {
  inFlight,
  effect: replace(inFlight, { run: () => "SELECT 2" }),
};
const saved = box.inFlight;
write(saved.run()); // replaced-in-flight-method
