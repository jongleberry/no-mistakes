import { other as submit } from "pkg";

submit({ tag });
submit?.({ tag: "a" });
obj.submit({});
obj?.submit({});
obj["submit"]({});
submit.call(null, {});
submit.apply(null, [{}]);
new submit({});
submit`query`;
submitAll({});
Submit({});

export function otherSpelling(submit: Submit) {
  const send = submit;
  send({});
}
(ready ? submit : other)({});
(submit || other)({});
submit.bind(null)({});
import("submit");
// no-mistakes-disable-next-line require-options-on-imported-call
submit({});
