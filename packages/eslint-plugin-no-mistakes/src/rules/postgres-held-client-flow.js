"use strict";

const { normal } = require("./postgres-held-client-holds");
const { execList } = require("./postgres-held-client-statements");

function analyzeHeldClients(program, context, env, onCall) {
  const state = { context, env, judged: new Set(), onCall, seen: new Set(), stack: new Set() };
  execList(program?.body, normal(new Map()), state);
}

module.exports = { analyzeHeldClients };
