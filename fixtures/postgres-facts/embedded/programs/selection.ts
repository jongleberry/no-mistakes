import { sql } from "@example/db";

export function switchTernary(provider: string, expired: boolean) {
  switch (provider) {
    case "github":
      return expired ? "SELECT g_old" : "SELECT g_new";
    case "other":
      return expired ? "SELECT o_old" : "SELECT o_new";
    default:
      throw new Error("provider");
  }
}

export function switchIf(provider: string, expired: boolean) {
  switch (provider) {
    case "github": {
      if (expired) {
        return "SELECT if_g_old";
      } else {
        return "SELECT if_g_new";
      }
    }
    case "other":
      if (expired) return "SELECT if_o_old";
      else return "SELECT if_o_new";
    default:
      throw new Error("provider");
  }
}

export function elseIf(name: string, flag: boolean, other: boolean) {
  switch (name) {
    case "a":
      if (flag) return "SELECT ei_a";
      else if (other) return "SELECT ei_b";
      else return "SELECT ei_c";
    default:
      throw new Error("name");
  }
}

export function defaultTernary(kind: string, expired: boolean) {
  switch (kind) {
    case "kept":
      return "SELECT kept";
    default:
      return expired ? "SELECT def_old" : "SELECT def_new";
  }
}

export function githubSide(provider: string) {
  switch (provider) {
    case "github":
      return "SELECT gh_a";
    case "other":
      return "SELECT gh_b";
    default:
      throw new Error("provider");
  }
}

export function freshSide(provider: string) {
  switch (provider) {
    case "github":
      return "SELECT fr_a";
    case "other":
      return "SELECT fr_b";
    default:
      throw new Error("provider");
  }
}

export function ternarySwitch(provider: string, expired: boolean) {
  return expired ? githubSide(provider) : freshSide(provider);
}

export function ifElseReturns(provider: string, expired: boolean) {
  if (provider === "github") {
    return expired ? "SELECT ie_g_old" : "SELECT ie_g_new";
  } else {
    return expired ? "SELECT ie_o_old" : "SELECT ie_o_new";
  }
}

export function everyTest(
  name: string,
  flag: boolean,
  other: boolean,
  count: number,
  row: { expired: boolean },
) {
  switch (name) {
    case "id":
      return name ? "SELECT id_a" : "SELECT id_b";
    case "flag":
      return flag ? "SELECT flag_a" : "SELECT flag_b";
    case "not":
      return !flag ? "SELECT not_a" : "SELECT not_b";
    case "eq":
      return name === "github" ? "SELECT eq_a" : "SELECT eq_b";
    case "and":
      return flag && other ? "SELECT and_a" : "SELECT and_b";
    case "or":
      return flag || other ? "SELECT or_a" : "SELECT or_b";
    case "member":
      return row.expired ? "SELECT mem_a" : "SELECT mem_b";
    case "lit":
      return "github" ? "SELECT lit_a" : "SELECT lit_b";
    case "bool":
      return true ? "SELECT bool_a" : "SELECT bool_b";
    case "null":
      return name === null ? "SELECT null_a" : "SELECT null_b";
    case "undef":
      return name === undefined ? "SELECT undef_a" : "SELECT undef_b";
    case "num":
      return count === 1 ? "SELECT num_a" : "SELECT num_b";
    case "sql":
      return flag ? sql`SELECT tagged_old` : sql`SELECT tagged_new`;
    default:
      throw new Error("name");
  }
}

export function nonLiteral(provider: string, extra: string) {
  switch (provider) {
    case "github":
      return extra ? "SELECT g_kept" : extra;
    case "other":
      return "SELECT o_kept";
    default:
      throw new Error("provider");
  }
}

export function added(name: string, extra: string) {
  switch (name) {
    case "a":
      return extra + "tail";
    default:
      throw new Error("name");
  }
}

export function callTest(name: string) {
  switch (name) {
    case "a":
      return flag() ? "SELECT call_a" : "SELECT call_b";
    default:
      throw new Error("name");
  }
}

function flag(): boolean {
  return true;
}

export function partialIf(name: string, on: boolean) {
  switch (name) {
    case "a":
      if (on) return "SELECT partial";
    default:
      throw new Error("name");
  }
}

export function localArm(name: string) {
  switch (name) {
    case "a": {
      const text = "SELECT local";
      return text;
    }
    default:
      throw new Error("name");
  }
}

export function overBound(provider: string, left: boolean, right: boolean) {
  switch (provider) {
    case "a":
      return left ? (right ? "SELECT a1" : "SELECT a2") : right ? "SELECT a3" : "SELECT a4";
    case "b":
      return left ? (right ? "SELECT b1" : "SELECT b2") : right ? "SELECT b3" : "SELECT b4";
    case "c":
      return left ? (right ? "SELECT c1" : "SELECT c2") : right ? "SELECT c3" : "SELECT c4";
    case "d":
      return left ? (right ? "SELECT d1" : "SELECT d2") : right ? "SELECT d3" : "SELECT d4";
    case "e":
      return left ? (right ? "SELECT e1" : "SELECT e2") : right ? "SELECT e3" : "SELECT e4";
    default:
      throw new Error("provider");
  }
}

export function repeatedMember(row: { status?: boolean }) {
  return row.status ? (row.status ? "SELECT once" : "SELECT hidden") : "SELECT off";
}

export function dottedMember(row: { account?: { active?: boolean } }) {
  return row["account.active"]
    ? "SELECT bracket"
    : row.account.active
      ? "SELECT dotted"
      : "SELECT neither";
}

export function compoundUnder(
  a: boolean,
  b: boolean,
  c: boolean,
  d: boolean,
  e: boolean,
  f: boolean,
) {
  return (a || b) && (c || d) && (e || f) ? "SELECT yes" : "SELECT no";
}

export function compoundBound(
  a: boolean,
  b: boolean,
  c: boolean,
  d: boolean,
  e: boolean,
  f: boolean,
  g: boolean,
  h: boolean,
) {
  return (a || b) && (c || d) && (e || f) && (g || h) ? "SELECT yes" : "SELECT no";
}

export function emptyLength() {
  return [].length ? "TRUNCATE rows" : "SELECT 1";
}

export function exactLength(selector: string) {
  switch (selector) {
    case "one":
      return ["a"].length === 1 ? "SELECT 1" : "TRUNCATE rows";
    default:
      throw new Error("selector");
  }
}

export function openLength(rows: string[]) {
  return rows.length ? "TRUNCATE rows" : "SELECT 1";
}
