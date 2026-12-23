import type { Imported } from "./types";

export type Name = "type.literal" | `type.template`;
export interface Shape {
  "interface.key": string;
  "interface.method"(): "interface.return";
}
export type Picked = Shape["interface.key"];
export type Loaded = import("./import-type").Loaded;
declare const ambient: "declare.const";
declare let ambientValue: string;
declare function ambientFunction(value: "declare.param"): void;
declare class AmbientClass {
  "declare.member": string;
}
declare enum AmbientEnum {
  A = "declare.enum",
}
declare namespace AmbientSpace {
  export const value: "declare.namespace";
}
declare module "declare-module" {
  export const value = "declare.module.value";
}
declare global {
  interface Window {
    "declare.global": string;
  }
}

export class Holder implements Shape {
  declare "declare.field": string;
  "interface.key" = "value.field";
  "interface.method"(): "interface.return" {
    return "interface.return";
  }
}

export namespace Runtime {
  export const value = "value.namespace";
}

export const make = <T extends "type.constraint">(value = "value.default" as "type.cast") =>
  new Map<"type.argument", string>([[value as unknown as "type.argument", "value.argument"]]);
