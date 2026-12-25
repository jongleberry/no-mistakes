import { read } from "@example/db";
import { format } from "@example/text";
import createApp from "@example/server";
import { load as missingLoad } from "./generated/client";
import * as gen from "./generated/client";
import * as clean from "./clean";
import * as dynDirty from "./ns-dynamic-dirty";
import * as exportedLet from "./exported-let";
import * as nsTables from "./ns-tables";
import { crossFileClean, crossFileLoaders } from "./ns-tables";

type Load = (id: string) => unknown;

class UserRepo {
  nested = { load: (id: string) => read(id) };

  load(id: string) {
    return read(id);
  }

  static all(id: string) {
    return read(id);
  }
}

function makeClient() {
  return { load: (id: string) => read(id) };
}

const repo = new UserRepo();
const client = makeClient();
const pkgLog = createApp.log();
const plain = { trim: (id: string) => id.trim() };
const dirty = { item: (id: string) => read(id) };

nsTables.sameFileLoaders.item = (id) => read(id);

export function mutateDynDirty(section: "handlers") {
  dynDirty[section].extra = read;
}

const instanceLoaders = { user: repo.load };
const staticLoaders = { user: UserRepo.all };
const factoryLoaders = { user: client.load };
const nestedLoaders = { user: repo.nested.load };
const pkgLoaders = { log: pkgLog.info };
const plainLoaders = { trim: plain.trim };
const repoStores = { user: new UserRepo() };
const missingMember = { item: missingLoad };
const missingNsMember = { item: gen.load };
const packageMember = { item: format };

export function tableMembers(
  ids: string[],
  kind: string,
  deps: { load: Load },
) {
  const paramLoaders = { user: deps.load };
  const dispatch = (k: string, id: string) => dirty[k](id);
  for (const id of ids) {
    instanceLoaders[kind](id); // reported
    staticLoaders[kind](id); // reported
    paramLoaders[kind](id);
    factoryLoaders[kind](id); // reported
    nestedLoaders[kind](id); // reported
    pkgLoaders[kind](id);
    plainLoaders[kind](id);
    repoStores[kind].load(id);

    missingMember[kind](id); // reported
    missingNsMember[kind](id); // reported
    packageMember[kind](id);

    nsTables.sameFileLoaders[kind](id); // reported
    nsTables.sameFileClean[kind](id);
    crossFileLoaders[kind](id); // reported
    crossFileClean[kind](id);

    exportedLet[kind](id); // reported
    clean[kind](id);
    dynDirty.handlers[kind](id); // reported

    let localLoad = dirty[kind];
    localLoad(id); // reported
    let cleanLoad = plain[kind];
    cleanLoad(id);
    let deferred: Load;
    deferred = dirty[kind];
    deferred(id); // reported
    const { [kind]: pick } = dirty;
    pick(id); // reported
    const { [kind]: cleanPick } = plain;
    cleanPick(id);
    const { [kind]: fallback = read } = plain;
    fallback(id); // reported
    dispatch(kind, id);
  }
}
