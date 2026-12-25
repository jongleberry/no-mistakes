import { other as submit } from "pkg";

submit({});
submit?.({});
submit<string>({});
submit!({});
(submit as Submit)({});
(0, submit)({});
submit();
submit({ ...options });
submit({ tag: undefined });

export function localConst(f: Submit) {
  const submit = f;
  submit({});
}

export function parameter(submit: Submit) {
  submit({});
}

export function localFunction() {
  function submit(options: object) {}
  submit({});
}

export function destructured(deps: Deps) {
  const { submit } = deps;
  submit({});
}
