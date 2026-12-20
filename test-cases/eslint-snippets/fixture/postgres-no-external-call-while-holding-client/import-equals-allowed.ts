import { Pool } from "pg";
import api = require("service");
import allowedApi = require("service");
import local = require("./local-service");
import type typedApi = require("service");

namespace LocalNamespace {
  export class Client {
    async send() {}
  }
  export async function send() {}
}

import Alias = LocalNamespace.Client;

const pool = new Pool();
const localClient = new local.Client();
const aliasClient = new Alias();
const afterClient = new api.Client();

export async function localDirectCall() {
  const client = await pool.connect();
  await local();
  client.release();
}

export async function localMemberCall() {
  const client = await pool.connect();
  await local.send();
  client.release();
}

export async function localConstructedCall() {
  const client = await pool.connect();
  await localClient.send();
  client.release();
}

export async function aliasConstructedCall() {
  const client = await pool.connect();
  await aliasClient.send();
  client.release();
}

export async function allowedReceiverCall() {
  const client = await pool.connect();
  await allowedApi.send();
  client.release();
}

export async function afterReleaseCalls(_typed?: typedApi.Client) {
  const client = await pool.connect();
  client.release();
  await api.send();
  await afterClient.send();
}
