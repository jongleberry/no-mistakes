import { read } from "@example/db";
import * as nsPlain from "./ns-write-clean";
import * as nsDirty from "./ns-write-dirty";
import * as nsDynDirty from "./ns-write-dyn-dirty";

type AnyTable = Record<string, any>;

const localStaticPlain: AnyTable = { trim: (id: string) => id.trim() };
const localDynPlain: AnyTable = { trim: (id: string) => id.trim() };
const localAssignPlain: AnyTable = { trim: (id: string) => id.trim() };
const localDefinePlain: AnyTable = { trim: (id: string) => id.trim() };
const localDefineManyPlain: AnyTable = { trim: (id: string) => id.trim() };
const localReflectPlain: AnyTable = { trim: (id: string) => id.trim() };

const localStaticDirty: AnyTable = { trim: (id: string) => id.trim() };
const localDynDirty: AnyTable = { trim: (id: string) => id.trim() };
const localAssignDirty: AnyTable = { trim: (id: string) => id.trim() };
const localDefineDirty: AnyTable = { trim: (id: string) => id.trim() };
const localDefineManyDirty: AnyTable = { trim: (id: string) => id.trim() };
const localReflectDirty: AnyTable = { trim: (id: string) => id.trim() };

export function writeMatrix(ids: string[], kind: string, section: "handlers") {
  localStaticPlain.timeout = 5;
  localDynPlain[kind] = 5;
  Object.assign(localAssignPlain, { status: "running" });
  Object.defineProperty(localDefinePlain, "mode", { value: "fast" });
  Object.defineProperties(localDefineManyPlain, { mode: { value: "fast" } });
  Reflect.set(localReflectPlain, "depth", 1);

  localStaticDirty.item = read;
  localDynDirty[kind] = read;
  Object.assign(localAssignDirty, { item: read });
  Object.defineProperty(localDefineDirty, "item", { value: read });
  Object.defineProperties(localDefineManyDirty, { item: { value: read } });
  Reflect.set(localReflectDirty, "item", read);

  nsPlain.handlers.timeout = 5;
  nsPlain[section].retries = 2;
  Object.assign(nsPlain.meta, { retries: 2 });
  Reflect.set(nsPlain.meta, "depth", 1);
  Object.defineProperty(nsPlain.meta, "mode", { value: "fast" });
  Object.defineProperties(nsPlain.meta, { note: { value: "ok" } });

  nsDirty.staticWrite.item = read;
  Object.assign(nsDirty.assigned, { item: read });
  Reflect.set(nsDirty.reflected, "item", read);
  Object.defineProperty(nsDirty.defined, "item", { value: read });
  Object.defineProperties(nsDirty.definedMany, { item: { value: read } });
  nsDynDirty[section].item = read;

  for (const id of ids) {
    localStaticPlain[kind](id);
    localDynPlain[kind](id);
    localAssignPlain[kind](id);
    localDefinePlain[kind](id);
    localDefineManyPlain[kind](id);
    localReflectPlain[kind](id);

    localStaticDirty[kind](id); // reported
    localDynDirty[kind](id); // reported
    localAssignDirty[kind](id); // reported
    localDefineDirty[kind](id); // reported
    localDefineManyDirty[kind](id); // reported
    localReflectDirty[kind](id); // reported

    nsPlain.handlers[kind](id);
    nsPlain.meta[kind](id);

    nsDirty.staticWrite[kind](id); // reported
    nsDirty.assigned[kind](id); // reported
    nsDirty.reflected[kind](id); // reported
    nsDirty.defined[kind](id); // reported
    nsDirty.definedMany[kind](id); // reported
    nsDynDirty.handlers[kind](id); // reported
  }
}
