import { Pool } from "pg";
import api = require("service");
import defaultApi from "service";
import { send } from "service";
import * as nsApi from "service";

const pool = new Pool();

export async function namedDirectCall() {
  const client = await pool.connect();
  await send();
  client.release();
}

export async function defaultDirectCall() {
  const client = await pool.connect();
  await defaultApi();
  client.release();
}

export async function namespaceMemberCall() {
  const client = await pool.connect();
  await nsApi.send();
  client.release();
}

export async function erasedTypeShadowCall() {
  type api = string;
  const _label: api = "synthetic";
  const client = await pool.connect();
  await api();
  client.release();
}
