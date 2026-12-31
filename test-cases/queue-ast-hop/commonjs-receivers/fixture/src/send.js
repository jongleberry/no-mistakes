const q = require("./barrel");
q.mail.add("forward", {});
q.tags.add("quiet");
const { mail, tags } = require("./jobs");
mail.add("direct", {});
tags.add("quiet");
const { mail: queue, tags: set } = require("./short");
queue.add("alias", {});
set.add("quiet");
const named = require("./renamed").mail;
const ordinary = require("./renamed").tags;
named.add("member", {});
ordinary.add("quiet");
require("./direct").mail.add("inline", {});
require("./direct").tags.add("quiet");
const plain = require("./plain");
function choose(name) {
  q[name].add("unknown", {});
  plain[name].add("quiet");
}
function shadowed(q) {
  const mail = new Set();
  q.mail.add("shadow", {});
  mail.add("shadow", {});
}
function fake(require) {
  const other = require("./jobs");
  other.mail.add("shadow", {});
}
const replaced = require("./reassigned");
replaced.mail.add("quiet");
function local() {
  const { mail: scoped, tags: quiet } = require("./jobs");
  scoped.add("local", {});
  quiet.add("quiet");
}
function sibling() {
  const scoped = new Set();
  scoped.add("quiet");
}
