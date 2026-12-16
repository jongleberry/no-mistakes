"use strict";

const { tokenize, TokenType } = require("@csstools/css-tokenizer");
const { literalString } = require("./ast-property-name");

const ENGINE_NAME = /^[a-zA-Z_0-9\-+:*]+$/;
const NTH_INDEX = /^[+-]?\d+$/;
const CLOSING_TOKEN = new Map([
  [TokenType.OpenParen, TokenType.CloseParen],
  [TokenType.Function, TokenType.CloseParen],
  [TokenType.OpenSquare, TokenType.CloseSquare],
  [TokenType.OpenCurly, TokenType.CloseCurly],
]);
const CLOSE_TOKENS = new Set([TokenType.CloseParen, TokenType.CloseSquare, TokenType.CloseCurly]);

function splitSelectorChain(text) {
  let failed = false;
  const tokens = tokenize(
    { css: text },
    {
      onParseError: () => {
        failed = true;
      },
    },
  );
  if (failed) return null;
  const segments = [];
  const stack = [];
  let start = 0;
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i];
    const type = token[0];
    if (type === TokenType.EOF) break;
    const expectedClose = CLOSING_TOKEN.get(type);
    if (expectedClose) {
      stack.push(expectedClose);
      continue;
    }
    if (CLOSE_TOKENS.has(type)) {
      if (stack.pop() !== type) return null;
      continue;
    }
    if (type === TokenType.Delim && token[1] === "`") return null;
    if (stack.length === 0 && type === TokenType.Delim && token[1] === ">") {
      let end = i;
      while (tokens[end + 1]?.[0] === TokenType.Delim && tokens[end + 1][1] === ">") end++;
      const run = end - i + 1;
      if (run > 2) return null;
      if (run === 2) {
        segments.push(tokens.slice(start, i));
        start = end + 1;
        i = end;
      }
    }
  }
  if (stack.length > 0) return null;
  segments.push(tokens.slice(start, tokens.length - 1));
  return segments;
}

function parseSegment(tokens, text, chained) {
  let start = 0;
  let end = tokens.length;
  while (start < end && tokens[start][0] === TokenType.Whitespace) start++;
  while (end > start && tokens[end - 1][0] === TokenType.Whitespace) end--;
  if (start === end) return undefined;
  const trimmed = tokens.slice(start, end);
  const segStart = trimmed[0][2];
  const segEnd = trimmed[trimmed.length - 1][3] + 1;
  let depth = 0;
  let eqToken = null;
  for (const token of trimmed) {
    const type = token[0];
    if (CLOSING_TOKEN.has(type)) depth++;
    else if (CLOSE_TOKENS.has(type)) depth--;
    else if (depth === 0 && type === TokenType.Delim && token[1] === "=") {
      eqToken = token;
      break;
    }
  }
  if (eqToken) {
    const engine = text.slice(segStart, eqToken[2]).trim();
    const body = text.slice(eqToken[3] + 1, segEnd);
    if (engine === "nth") {
      const normalized = body.trim();
      if (!NTH_INDEX.test(normalized) || !Number.isSafeInteger(Number(normalized))) {
        return undefined;
      }
      return JSON.stringify(["nth", body]);
    }
    if (engine === "css") return body ? JSON.stringify(["locator", body]) : undefined;
    if (chained) return undefined;
    // Playwright serializes `engine =body` as `engine=body`.
    const canonical = ENGINE_NAME.test(engine) ? engine + "=" + body : text.slice(segStart, segEnd);
    return JSON.stringify(["locator", canonical]);
  }
  const raw = text.slice(segStart, segEnd);
  if (
    chained &&
    ((trimmed.length === 1 && trimmed[0][0] === TokenType.String) || /^(?:\(*\/\/|\.\.)/.test(raw))
  ) {
    return undefined;
  }
  // Playwright infers XPath for standalone // paths, including (//iframe)[1].
  const xpath = !chained && /^(?:\(*\/\/|\.\.)/.test(raw);
  return JSON.stringify(["locator", xpath ? "xpath=" + raw : raw]);
}

// Each scope contains the static locator steps leading to its iframe.
// The last scope targets elements inside that frame, so it is not compared.
function locatorSteps(method, args) {
  if (!args.length && method === "first") return [JSON.stringify(["nth", "0"])];
  if (!args.length && method === "last") return [JSON.stringify(["nth", "-1"])];
  if (args.length !== 1) return [null];
  const [arg] = args;
  if (method === "nth") {
    const signed = arg.type === "UnaryExpression" && (arg.operator === "-" || arg.operator === "+");
    const value = signed ? arg.argument.value : arg.value;
    if (!Number.isInteger(value)) return [null];
    const index = signed && arg.operator === "-" ? -value : value;
    return [JSON.stringify(["nth", String(index === 0 ? 0 : index)])];
  }
  const text = literalString(arg);
  if (text === null) return [null];
  if (method !== "locator") return [JSON.stringify([method, text])];
  const segments = splitSelectorChain(text);
  if (!segments) return [null];
  const chained = segments.length > 1;
  const steps = [];
  for (const segment of segments) {
    const step = parseSegment(segment, text, chained);
    if (step === undefined) return [null];
    steps.push(step);
  }
  return steps;
}

function mergeScope(shorter, longer) {
  const aligned = shorter.length === longer.length;
  const merged = longer.slice();
  for (let j = 0; j < shorter.length; j++) {
    // One opaque selector can encode several steps. The remaining steps
    // may no longer line up, so keep the expanded path.
    if (!aligned && shorter[j] === null) return merged;
    merged[j] ??= shorter[j];
    if (shorter[j] !== null && shorter[j] !== merged[j]) return null;
  }
  return aligned ? merged : null;
}

function mergeFramePaths(left, right) {
  if (left.length !== right.length) return false;
  for (let i = 0; i < left.length - 1; i++) {
    const a = left[i];
    const b = right[i];
    const merged = a.length < b.length ? mergeScope(a, b) : mergeScope(b, a);
    if (!merged) return false;
    left[i] = merged;
  }
  return true;
}

module.exports = { mergeFramePaths, locatorSteps };
