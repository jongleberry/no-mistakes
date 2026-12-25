import sql, { type SQLStatement } from "sql-template-strings";
import { DEFAULT_LABEL as IMPORTED_DEFAULT_LABEL } from "./given-logger.mts";

const FORMATS: Record<string, string> = { string: "text", number: "count" };
const LEVELS = ["debug", "info"];
const DEFAULT_LABEL = "none";
const logger = {
  debug(_value: unknown) {},
};

export const customAppender = {
  append(statement: SQLStatement) {
    statement.append(sql` FOR UPDATE`);
  },
  add(statement: SQLStatement) {
    statement.append(sql` FOR UPDATE`);
  },
};

export function plainBody(statement: SQLStatement) {
  const parts = statement.strings;
  parts.splice(-1, 1, " FOR UPDATE");
}

export function localInCallback(statement: SQLStatement) {
  [1].forEach(() => {
    const parts = statement.strings;
    parts.splice(-1, 1, " FOR UPDATE");
  });
}

export function localInValuesCallback(statement: SQLStatement) {
  statement.values.forEach(() => {
    const parts = statement.strings;
    parts.splice(-1, 1, " FOR UPDATE");
  });
}

export function forOfInCallback(statement: SQLStatement) {
  [1].forEach(() => {
    for (const parts of [statement.strings]) {
      parts.splice(-1, 1, " FOR UPDATE");
    }
  });
}

export function directInCallback(statement: SQLStatement) {
  [1].forEach(() => {
    statement.strings.splice(-1, 1, " FOR UPDATE");
  });
}

export function writerInCallback(statement: SQLStatement, writer: { flush(): void }) {
  [1].forEach(() => {
    const w = writer;
    w.flush();
  });
}

export function writerOutsideCallback(statement: SQLStatement, writer: { flush(): void }) {
  const w = writer;
  w.flush();
}

export function plainLocalInCallback(statement: SQLStatement) {
  [1].forEach(() => {
    const label = statement.text.trim();
    label.toLowerCase();
    for (const tag of ["a", "b"]) {
      tag.toUpperCase();
    }
  });
}

export function lockInCallbackBody(statement: SQLStatement) {
  [undefined].forEach((x) => statement.append(sql` FOR UPDATE`));
}

export function lockInCallbackDefault(statement: SQLStatement) {
  [undefined].forEach((x = statement.append(sql` FOR UPDATE`)) => x);
}

export function stringsInCallbackDefault(statement: SQLStatement) {
  [undefined].forEach((x = statement.strings) => x.splice(-1, 1, " FOR UPDATE"));
}

export function plainCallbackDefault(statement: SQLStatement) {
  [undefined].forEach((x = "none") => x.trim());
}

export function logFormattedValues(statement: SQLStatement) {
  statement.values.forEach((value) => {
    const label = FORMATS[typeof value];
    logger.debug(label.toUpperCase());
  });
}

export function logLevelsInCallback(statement: SQLStatement) {
  statement.values.forEach(() => {
    for (const level of LEVELS) {
      level.toUpperCase();
    }
  });
}

export function logNullishDefault(statement: SQLStatement) {
  statement.values.forEach((value) => {
    const label = value ?? DEFAULT_LABEL;
    label.trim();
  });
}

export function logImportedDefault(statement: SQLStatement) {
  [undefined].forEach((value = IMPORTED_DEFAULT_LABEL) => value.trim());
}

export function logAliasedLogger(statement: SQLStatement) {
  statement.values.forEach((value) => {
    const out = logger;
    out.debug(value);
  });
}

export function logWithLocalArrow(statement: SQLStatement) {
  statement.values.forEach((value) => {
    const fmt = (x: unknown) => String(x);
    fmt(value);
  });
}

export function leakViaLocalArrow(statement: SQLStatement) {
  statement.values.forEach(() => {
    const getS = () => statement;
    const s = getS();
    s.strings.splice(-1, 1, " FOR UPDATE");
  });
}
