const clients = require("../client");
clients.api.get("/namespace");
clients.store.get("quiet");
const { api, store } = require("../client");
api.get("/direct");
store.get("quiet");
const { api: http, store: cache } = require("../http");
http.get("/alias");
cache.get("quiet");
const client = require("../client").api;
const map = require("../client").store;
client.get("/member");
map.get("quiet");
require("../http").api.get("/inline");
require("../http").store.get("quiet");
const plain = require("../plain");
const path = require("node:path");
function choose(name) {
  clients[name].get("/dynamic");
  plain[name].get("quiet");
  path.get("quiet");
}
import * as made from "../factory";
made.getHttp().get("/factory");
made.getStore().get("quiet");
const d = made.getHttp();
const s = made.getStore();
d.get("/held");
s.get("quiet");
function shadowed(clients, api, made, require) {
  clients.api.get("quiet");
  api.get("quiet");
  made.getHttp().get("quiet");
  const fake = require("axios");
  fake.get("quiet");
}
function local() {
  const scoped = require("../client").api;
  const ordinary = require("../client").store;
  scoped.get("/local");
  ordinary.get("quiet");
}
function sibling() {
  const scoped = new Map();
  scoped.get("quiet");
}
