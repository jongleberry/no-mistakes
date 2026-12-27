import { query } from "./db";
function second(first: string, last: string) { return last; }
function mixed(input: string) {
  if (input === "id") return "id";
  return input;
}
function computed(input: string) { return input.length * 2; }
function transform(input: string) { return input.toUpperCase(); }
export function lookup(name: string) {
  query(`SELECT ${second(name, "id")} FROM users`);
  query(`SELECT ${second("id", name)} FROM users`);
  query(`SELECT ${mixed(name)} FROM users`);
  query(`SELECT ${computed(name)} FROM users`);
  query(`SELECT ${transform(name)}, ${name} FROM users`);
}

function identity(input: string) { return input; }
const bound = identity.bind(null, process.env.SCHEMA);
query(`SELECT ${bound("id")} FROM users`);

function choose(a: string, b: string) { return a; }
choose = (a, b) => b;
query(`SELECT ${choose("id", process.env.SCHEMA)} FROM users`);
