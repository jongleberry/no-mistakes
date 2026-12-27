"use strict";

const MAX_SEGMENTS = 16;
const WILDCARD = Symbol("wildcard");

function text(maxLength, pattern) {
  return pattern
    ? { type: "string", minLength: 1, maxLength, pattern }
    : { type: "string", minLength: 1, maxLength };
}

function nonStar() {
  return text(128, "^(?!\\*$)[\\s\\S]+$");
}

// Segment rules run in assertPath so a bad path names the segment. A JSON Schema
// anyOf only says the value matched none of the alternatives.
const pathValue = {
  anyOf: [
    { type: "string", minLength: 1, maxLength: 256 },
    {
      type: "array",
      minItems: 1,
      maxItems: 32,
      items: { type: "string", minLength: 1, maxLength: 128 },
    },
  ],
};

function chain(properties, required) {
  return {
    type: "object",
    additionalProperties: false,
    required,
    properties: {
      message: text(512),
      staticOnly: { type: "boolean" },
      mode: { type: "string", enum: ["all", "mutation"] },
      ...properties,
    },
  };
}

const schema = [
  {
    type: "object",
    additionalProperties: false,
    properties: {
      chains: {
        type: "array",
        maxItems: 64,
        items: {
          anyOf: [
            chain({ path: pathValue }, ["path", "message"]),
            chain(
              {
                path: pathValue,
                receiver: { type: "string", enum: ["*"] },
              },
              ["path", "message", "receiver"],
            ),
            chain(
              {
                path: pathValue,
                receiver: nonStar(),
              },
              ["path", "message", "receiver"],
            ),
          ],
        },
      },
    },
  },
];

function shownPath(path) {
  return Array.isArray(path) ? path.join(".") : String(path);
}

function assertPath(path, receiver) {
  const named = typeof receiver === "string" && receiver !== "*";
  const parts = Array.isArray(path) ? path : String(path).split(".");
  const shown = shownPath(path);
  const empty = parts.findIndex((part) => part === "");
  if (empty !== -1) throw new Error(`empty segment at index ${empty} in '${shown}'`);
  const leadingStar = parts[0] === "*";
  const limit = leadingStar ? MAX_SEGMENTS : named ? MAX_SEGMENTS - 1 : MAX_SEGMENTS;
  if (parts.length > limit) {
    throw new Error(`path '${shown}' has ${parts.length} segments; the maximum is ${limit}`);
  }
  const tail = leadingStar ? parts.slice(1) : parts;
  const body = named ? [receiver, ...tail] : tail;
  if (body.every((part) => part === "*")) {
    throw new Error(
      `path '${shown}' contains only wildcards; at least one concrete segment is required`,
    );
  }
  if (body.at(-1) === "*") {
    throw new Error(
      `trailing '*' segment at index ${parts.length - 1} in '${shown}'; '*' is only allowed as a leading or middle segment`,
    );
  }
}

function assertChains(entries) {
  if (!Array.isArray(entries)) return;
  for (const entry of entries) {
    assertPath(entry.path, entry.receiver);
  }
}

function compile(entry) {
  assertPath(entry.path, entry.receiver);
  const parts = Array.isArray(entry.path) ? entry.path.slice() : entry.path.split(".");
  let wildcard = false;
  let body = parts;
  if (body[0] === "*") {
    wildcard = true;
    body = body.slice(1);
  }
  if (entry.receiver === "*") wildcard = true;
  else if (typeof entry.receiver === "string") {
    body = [entry.receiver, ...body];
    wildcard = false;
  }
  const display = body.join(".");
  const path = wildcard ? `*.${display}` : display;
  const mode = entry.mode === "mutation" ? "mutation" : "all";
  return {
    wildcard,
    staticOnly: entry.staticOnly === true,
    parts: body.map((part) => (part === "*" ? WILDCARD : part)),
    message: entry.message,
    path,
    mode,
  };
}

module.exports = { WILDCARD, schema, compile, assertChains };
