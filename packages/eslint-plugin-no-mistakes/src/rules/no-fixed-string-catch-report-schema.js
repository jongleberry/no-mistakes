"use strict";

const MAX_SEGMENTS = 16;
const WILDCARD = Symbol("wildcard");

const pathValue = {
  anyOf: [
    { type: "string", minLength: 1, maxLength: 256 },
    {
      type: "array",
      minItems: 1,
      maxItems: MAX_SEGMENTS,
      items: { type: "string", minLength: 1, maxLength: 128 },
    },
  ],
};

const patternList = { type: "array", items: { type: "string" } };
const messageSchema = { type: "string", minLength: 1, maxLength: 512 };

const schema = [
  {
    type: "object",
    additionalProperties: false,
    properties: {
      reporters: {
        type: "array",
        maxItems: 64,
        items: {
          anyOf: [
            { type: "string", minLength: 1, maxLength: 256 },
            {
              type: "object",
              additionalProperties: false,
              required: ["callee"],
              properties: {
                callee: pathValue,
                message: messageSchema,
              },
            },
            {
              type: "object",
              additionalProperties: false,
              required: ["source", "imported"],
              properties: {
                source: { type: "string", minLength: 1, maxLength: 256 },
                imported: { type: "string", minLength: 1, maxLength: 128 },
                member: pathValue,
                message: messageSchema,
              },
            },
          ],
        },
      },
      message: messageSchema,
      checkReporterArguments: { type: "boolean" },
      checkedPathPatterns: patternList,
      allowedPathPatterns: patternList,
    },
  },
];

function splitPath(rawPath, label, allowWildcard) {
  const parts = Array.isArray(rawPath) ? rawPath.slice() : String(rawPath).split(".");
  const shown = Array.isArray(rawPath) ? rawPath.join(".") : String(rawPath);
  const empty = parts.findIndex((part) => part === "");
  if (empty !== -1) {
    throw new Error(`Invalid reporter ${label} '${shown}': empty segment at index ${empty}`);
  }
  if (parts.length > MAX_SEGMENTS) {
    throw new Error(
      `Invalid reporter ${label} '${shown}': has ${parts.length} segments; the maximum is ${MAX_SEGMENTS}`,
    );
  }
  if (!allowWildcard) {
    const star = parts.indexOf("*");
    if (star !== -1) {
      throw new Error(
        `Invalid reporter ${label} '${shown}': '*' wildcard is not allowed at index ${star}`,
      );
    }
    return { parts, display: shown };
  }
  if (parts.every((part) => part === "*")) {
    throw new Error(
      `Invalid reporter ${label} '${shown}': contains only wildcards; at least one named segment is required`,
    );
  }
  if (parts.at(-1) === "*") {
    throw new Error(`Invalid reporter ${label} '${shown}': trailing '*' wildcard is not allowed`);
  }
  const wildcard = parts[0] === "*";
  const body = wildcard ? parts.slice(1) : parts;
  return {
    wildcard,
    parts: body.map((part) => (part === "*" ? WILDCARD : part)),
    display: wildcard ? `*.${body.join(".")}` : body.join("."),
  };
}

function compileReporters(entries) {
  if (!Array.isArray(entries)) return [];
  const compiled = [];
  for (const entry of entries) {
    if (typeof entry === "string") {
      const path = splitPath(entry, "callee", true);
      compiled.push({ kind: "callee", ...path });
      continue;
    }
    if (entry.callee !== undefined) {
      const path = splitPath(entry.callee, "callee", true);
      compiled.push({
        kind: "callee",
        ...path,
        ...(entry.message ? { message: entry.message } : {}),
      });
      continue;
    }
    const member = entry.member !== undefined ? splitPath(entry.member, "member", false) : null;
    const display = member
      ? `${entry.source}#${entry.imported}.${member.display}`
      : `${entry.source}#${entry.imported}`;
    compiled.push({
      kind: "import",
      source: entry.source,
      imported: entry.imported,
      member: member ? member.parts : [],
      display,
      ...(entry.message ? { message: entry.message } : {}),
    });
  }
  return compiled;
}

module.exports = {
  WILDCARD,
  compileReporters,
  schema,
};
