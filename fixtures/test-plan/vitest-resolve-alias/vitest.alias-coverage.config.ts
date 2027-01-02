import { defineConfig } from "vitest/config";
import * as webNs from "./shared-web-alias";
import { aliasBundle } from "./shared-bundle";
import { webAlias as barreledAlias, missingCycle } from "./shared-barrel";
import { webAlias as starAlias } from "./shared-star-barrel";
import { reassignedAliases } from "./shared-reassigned";
import { nope } from "./does-not-exist";

const reqBundle = require("./shared-bundle");
const reqDirect = require("./shared-web-alias");
const localBundle = { web: { "@/banner": "./mocks/banner-stub.tsx" } };
const cyclicA: any = cyclicB;
const cyclicB: any = cyclicA;
declare const unknownIdent: any;
declare const unknownNs: any;
declare function getObj(): any;

export default defineConfig({
  test: {
    projects: [
      { resolve: { alias: webNs.webAlias }, test: { name: "ns", include: ["ordered/**/*.test.ts"] } },
      { resolve: { alias: aliasBundle.web }, test: { name: "member", include: ["ordered/**/*.test.ts"] } },
      { resolve: { alias: reqBundle.web }, test: { name: "req", include: ["ordered/**/*.test.ts"] } },
      { resolve: { alias: reqDirect }, test: { name: "req-direct", include: ["ordered/**/*.test.ts"] } },
      { resolve: { alias: localBundle.web }, test: { name: "local-member", include: ["aliased/**/*.test.ts"] } },
      { resolve: { alias: barreledAlias }, test: { name: "barrel", include: ["ordered/**/*.test.ts"] } },
      { resolve: { alias: starAlias }, test: { name: "star", include: ["ordered/**/*.test.ts"] } },
      {
        resolve: {
          alias: [
            ...Object.entries(webNs.webAlias).map(function ([find, replacement]) {
              return { find, replacement };
            }),
            ...Object.entries(webNs.webAlias).map(([find, replacement]) => {
              return { find, replacement };
            }),
          ],
        },
        test: { name: "fn-entries", include: ["ordered/**/*.test.ts"] },
      },
      {
        resolve: {
          alias: [
            ...nope,
            ...missingCycle,
            ...reassignedAliases,
            ...aliasBundle.missing,
            ...aliasBundle.list.missing,
            ...localBundle.missing,
            ...cyclicA,
            ...unknownIdent,
            ...unknownNs.web,
            ...getObj().web,
            ...Object.entries(webNs.webAlias).map(async ([find, replacement]) => ({ find, replacement })),
            ...Object.entries(webNs.webAlias).map(([a, a]) => ({ find: a, replacement: a })),
            ...Object.entries(webNs.webAlias).map(([find, replacement]) => ({ find, replacement, extra: true })),
            ...Object.entries(webNs.webAlias).map((entry) => ({ find: entry[0], replacement: entry[1] })),
            ...Object.entries(webNs.webAlias).map(([find, replacement]) => ({ other: find, replacement })),
            ...Object.entries(webNs.webAlias).filter((x) => Boolean(x)),
          ],
        },
        test: { name: "unread-forms", include: ["aliased/**/*.test.ts"] },
      },
    ],
  },
});
