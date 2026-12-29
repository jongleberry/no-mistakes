"use strict";

function assertKnownNames(entries, names, key) {
  const unknown = entries.filter((name) => !names.has(name));
  if (unknown.length > 0) {
    throw new Error(
      `pagination-no-exact-limit-has-next: every ${key} entry must be in 'names': ${unknown.join(", ")}`,
    );
  }
}

// `true` covers every checked name; a list covers only the names in it.
function unverifiedNames(option, names, key) {
  if (!Array.isArray(option)) return option ? names : new Set();
  assertKnownNames(option, names, key);
  return new Set(option);
}

// String entries keep the original both-context meaning. Object entries scope one name.
function unverifiedLengthScopes(option, names) {
  const scopes = { both: new Set(), bindings: new Set(), properties: new Set() };
  if (!Array.isArray(option)) {
    if (option) scopes.both = new Set(names);
    return scopes;
  }
  assertKnownNames(
    option.map((entry) => (typeof entry === "string" ? entry : entry.name)),
    names,
    "checkUnverifiedLengths",
  );
  for (const entry of option) {
    if (typeof entry === "string") scopes.both.add(entry);
    else scopes[entry.scope].add(entry.name);
  }
  return scopes;
}

const stringList = { type: "array", items: { type: "string", minLength: 1 }, uniqueItems: true };
const unverifiedLengthTarget = {
  type: "object",
  properties: {
    name: { type: "string", minLength: 1 },
    scope: { enum: ["bindings", "properties"] },
  },
  required: ["name", "scope"],
  additionalProperties: false,
};
const unverifiedLengthList = {
  type: "array",
  items: { anyOf: [{ type: "string", minLength: 1 }, unverifiedLengthTarget] },
  uniqueItems: true,
};

module.exports = {
  stringList,
  unverifiedLengthList,
  unverifiedLengthScopes,
  unverifiedNames,
};
