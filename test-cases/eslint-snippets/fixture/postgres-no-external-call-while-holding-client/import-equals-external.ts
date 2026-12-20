import { Pool } from "pg";
import api = require("service");
import ServiceClient = require("service");

const pool = new Pool();
const constructed = new api.Client();
const directConstructed = new ServiceClient();

export async function directCall() {
  const client = await pool.connect();
  await api();
  client.release();
}

export async function memberCall() {
  const client = await pool.connect();
  await api.send();
  client.release();
}

export async function constructedMemberCall() {
  const client = await pool.connect();
  await constructed.send();
  client.release();
}

export async function directConstructedCall() {
  const client = await pool.connect();
  await directConstructed.send();
  client.release();
}
