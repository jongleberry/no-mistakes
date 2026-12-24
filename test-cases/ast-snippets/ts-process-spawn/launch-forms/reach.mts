import { exec, fork } from "node:child_process";

declare let child: unknown;
declare const flag: boolean;

export const promise = new Promise(() => fork("s/r-new-promise.mjs"));
child = fork("s/r-assignment.mjs");
fork("s/r-on.mjs").on("exit", () => {});
export const all = Promise.all([fork("s/r-all.mjs")]);
export const expression = function () {
  fork("s/r-function-expression.mjs");
};
switch (flag) {
  case true:
    fork("s/r-switch.mjs");
}
export const ternary = flag ? fork("s/r-ternary.mjs") : null;
flag && fork("s/r-and.mjs");
do fork("s/r-do.mjs");
while (flag);
export const spread = { ...fork("s/r-object-spread.mjs") };
void exec("node s/r-void.mjs");

export class Runner {
  field = fork("s/r-class-field.mjs");
  static {
    fork("s/r-static-block.mjs");
  }
  run() {
    this.field = fork("s/r-class-method.mjs");
  }
}

export default {
  run() {
    fork("s/r-default-object.mjs");
  },
};
