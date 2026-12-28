import { query } from "@example/db";
import { filtered, memberFiltered, replace } from "./helpers.mts";
import { locked, plain } from "./fragments.mts";

export async function threeReads() {
  const options = { filter: locked };
  await query(filtered(options)); // LOCK
  await query(memberFiltered(options)); // LOCK
  await query(filtered(options)); // LOCK
}

export async function threePlainReads() {
  const options = { filter: plain };
  await query(filtered(options));
  await query(memberFiltered(options));
  await query(filtered(options));
}

export async function logged() {
  const options = { filter: locked };
  await query(filtered(options)); // LOCK
  console.log(options);
  await query(filtered(options)); // LOCK
}

export async function loggedPlain() {
  const options = { filter: plain };
  await query(filtered(options));
  console.log(options);
  await query(filtered(options));
}

export async function writtenFirst() {
  const options = { filter: plain };
  replace(options);
  await query(memberFiltered(options)); // GAP
  await query(filtered(options)); // GAP
}
