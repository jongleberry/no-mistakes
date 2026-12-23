import { Setting } from "@app/settings";
import { Setting as S } from "@app/settings";
import { "Setting" as Quoted } from "@app/settings";
import * as cfg from "@app/settings";
import legacy = require("@app/settings");
import Settings = cfg.Setting;
const required = require("@app/settings");
const { Setting: Destructured } = require("@app/settings");
const { Setting: Defaulted = Fallback } = require("@app/settings");
const Member = require("@app/settings").Setting;
const Alias = S;
const { Setting: FromNamespace } = cfg;

export async function build() {
  const lazy = await import("@app/settings");
  const { Setting: Lazy } = await import("@app/settings");
  return [
    new Setting({ key: "named" }),
    new S({ key: "alias" }),
    new Quoted({ key: "quoted-import" }),
    new cfg.Setting({ key: "namespace" }),
    new cfg["Setting"]({ key: "namespace-computed" }),
    cfg?.Setting({ key: "namespace-optional" }),
    (cfg?.Setting)({ key: "namespace-optional-wrapped" }),
    new legacy.Setting({ key: "import-equals" }),
    new Settings({ key: "entity-alias" }),
    new required.Setting({ key: "require-member" }),
    new Destructured({ key: "require-destructured" }),
    new Defaulted({ key: "require-defaulted" }),
    new Member({ key: "require-property" }),
    new Alias({ key: "const-alias" }),
    new FromNamespace({ key: "namespace-destructured" }),
    new lazy.Setting({ key: "dynamic-import" }),
    new Lazy({ key: "dynamic-destructured" }),
    (0, S)({ key: "sequence" }),
    (S as any)({ key: "cast-callee" }),
    S!<string>({ key: "instantiated" }),
  ];
}
