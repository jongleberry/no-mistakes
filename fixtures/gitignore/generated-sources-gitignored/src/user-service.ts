import { GetUserDocument } from "./gql/graphql";
import { existing } from "./gql/existing";
import type { DtsOnly } from "./dts/types";
import { routeTree } from "@/routeTree.gen";
import { OrgDoc } from "@fixture/gql";

export function loadUser(extra?: DtsOnly) {
  return { GetUserDocument, existing, extra, routeTree, OrgDoc };
}
