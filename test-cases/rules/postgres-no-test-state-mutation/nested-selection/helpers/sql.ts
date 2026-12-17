import { sql } from "@example/db";

export function switchTernary(provider: string, expired: boolean) {
  switch (provider) {
    case "github":
      return expired ? "SELECT g_old FROM accounts" : "SELECT g_new FROM accounts";
    case "other":
      return expired ? "SELECT o_old FROM accounts" : "SELECT o_new FROM accounts";
    default:
      throw new Error("provider");
  }
}

export function githubSide(provider: string) {
  switch (provider) {
    case "github":
      return "SELECT gh_a FROM sides";
    case "other":
      return "SELECT gh_b FROM sides";
    default:
      throw new Error("provider");
  }
}

export function freshSide(provider: string) {
  switch (provider) {
    case "github":
      return "SELECT fr_a FROM sides";
    case "other":
      return "SELECT fr_b FROM sides";
    default:
      throw new Error("provider");
  }
}

export function ternarySwitch(provider: string, expired: boolean) {
  return expired ? githubSide(provider) : freshSide(provider);
}

export function ifElseReturns(provider: string, expired: boolean) {
  if (provider === "github") {
    return expired ? "SELECT ie_g_old FROM branches" : "SELECT ie_g_new FROM branches";
  }
  return expired ? "SELECT ie_o_old FROM branches" : "SELECT ie_o_new FROM branches";
}

export function switchIf(provider: string, expired: boolean) {
  switch (provider) {
    case "github":
      if (expired) {
        return "SELECT if_g_old FROM arms";
      } else {
        return "SELECT if_g_new FROM arms";
      }
    case "other":
      if (expired) return sql`SELECT if_o_old FROM arms`;
      else return sql`SELECT if_o_new FROM arms`;
    default:
      throw new Error("provider");
  }
}

export function nonLiteral(provider: string, extra: string) {
  switch (provider) {
    case "github":
      return extra ? "SELECT g_kept FROM holes" : extra;
    case "other":
      return "SELECT o_kept FROM holes";
    default:
      throw new Error("provider");
  }
}

export function overBound(provider: string, left: boolean, right: boolean) {
  switch (provider) {
    case "a":
      return left
        ? right
          ? "SELECT a1 FROM bound"
          : "SELECT a2 FROM bound"
        : right
          ? "SELECT a3 FROM bound"
          : "SELECT a4 FROM bound";
    case "b":
      return left
        ? right
          ? "SELECT b1 FROM bound"
          : "SELECT b2 FROM bound"
        : right
          ? "SELECT b3 FROM bound"
          : "SELECT b4 FROM bound";
    case "c":
      return left
        ? right
          ? "SELECT c1 FROM bound"
          : "SELECT c2 FROM bound"
        : right
          ? "SELECT c3 FROM bound"
          : "SELECT c4 FROM bound";
    case "d":
      return left
        ? right
          ? "SELECT d1 FROM bound"
          : "SELECT d2 FROM bound"
        : right
          ? "SELECT d3 FROM bound"
          : "SELECT d4 FROM bound";
    case "e":
      return left
        ? right
          ? "SELECT e1 FROM bound"
          : "SELECT e2 FROM bound"
        : right
          ? "SELECT e3 FROM bound"
          : "SELECT e4 FROM bound";
    default:
      throw new Error("provider");
  }
}
