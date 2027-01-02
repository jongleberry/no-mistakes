import { badAlias } from "@/other/routeTree.gen";
import { typo } from "./typo.js";
import { missing } from "./missing";

function require(specifier: string) {
  return specifier;
}

const target = "./gql/graphql";

export const nearMisses = {
  badAlias,
  typo,
  missing,
  shadowed: require("./gql/graphql"),
  reassigned: import(target),
};
