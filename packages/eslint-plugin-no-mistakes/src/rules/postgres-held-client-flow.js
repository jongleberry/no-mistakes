"use strict";

const { normal } = require("./postgres-held-client-join");
const { execList } = require("./postgres-held-client-statements");

function analyzeHeldClients(program, context, env, onCall) {
  const state = {
    context,
    env,
    onCall,
    seen: new Set(),
    stack: new Set(),
    throwStacks: [],
  };
  execList(program?.body, normal(new Map()), state);
}

module.exports = { analyzeHeldClients };
