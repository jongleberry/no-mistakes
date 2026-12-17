import { write } from "@example/db";
import {
  ifElseReturns,
  nonLiteral,
  overBound,
  switchIf,
  switchTernary,
  ternarySwitch,
} from "../helpers/sql";

export function exercise(
  provider: string,
  expired: boolean,
  extra: string,
  left: boolean,
  right: boolean,
) {
  write(switchTernary(provider, expired));
  write(ternarySwitch(provider, expired));
  write(ifElseReturns(provider, expired));
  write(switchIf(provider, expired));
  write(nonLiteral(provider, extra));
  write(overBound(provider, left, right));
}
