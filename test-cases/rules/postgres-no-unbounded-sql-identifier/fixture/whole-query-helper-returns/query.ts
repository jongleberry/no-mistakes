import { query } from "@example/db";
import { tables } from "./tables";
import "./write";

function inventory() {
  return `SELECT sku FROM ${process.env.WAREHOUSE}.stock`;
}
query(inventory());

const filtered = (schema: string, count: number) =>
  `SELECT sku FROM ${schema}.stock WHERE units > ${count}`;
query(filtered(process.env.REGION, Number(process.env.MIN)));
query(filtered("public", Number(process.env.MIN)));

function byValue() {
  return `SELECT sku FROM stock WHERE units > ${process.env.MIN}`;
}
query(byValue());

function uncertain(flag: boolean) {
  if (flag) return `SELECT sku FROM ${process.env.OTHER}.stock`;
  return "SELECT sku FROM stock";
}
query(uncertain(false));

function registry() {
  return `SELECT sku FROM ${tables.stock}`;
}
query(registry());

let replaced = () => `SELECT sku FROM ${process.env.OLD}.stock`;
replaced = () => "SELECT sku FROM stock";
query(replaced());

async function pending() {
  return `SELECT sku FROM ${process.env.ASYNC}.stock`;
}
query(pending());

function collision() {
  return `SELECT sku FROM sql_placeholder_1 WHERE units > ${process.env.MIN}`;
}
query(collision());

function bound() {
  return "SELECT sku FROM stock WHERE units > $1";
}
query(bound(), [process.env.MIN]);

declare function chooseSchema(): string;
function unknownSchema() {
  return `SELECT sku FROM ${chooseSchema()}.stock`;
}
query(unknownSchema());

function scoped() {
  const process = { env: { SCHEMA: "public" } };
  return `SELECT sku FROM ${process.env.SCHEMA}.stock`;
}
query(scoped());
