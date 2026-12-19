import { query } from "@example/db";

export function compound(key: "a_votes" | "b_votes") {
  if (key !== "a_votes" && key !== "b_votes") throw new Error();
  return query(`SELECT id FROM ${key}`);
}

export function single(key: "a_votes" | "b_votes") {
  if (key !== "a_votes") throw new Error();
  return query(`SELECT id FROM ${key}`);
}

export function checkedSwitch(key: "a_votes" | "b_votes") {
  switch (key) {
    case "a_votes":
    case "b_votes":
      break;
    default:
      throw new Error();
  }
  return query(`SELECT id FROM ${key}`);
}

export function unchecked(key: "a_votes" | "b_votes") {
  return query(`SELECT id FROM ${key}`);
}

export function dynamic(key: string) {
  return query(`SELECT id FROM ${key}`);
}
