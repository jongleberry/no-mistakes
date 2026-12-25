import * as helpers from "./helpers";
import { load, trim } from "./load";

declare function rows(): Promise<{ save(): Promise<void> }[]>;

export async function reaching(ids: string[], kind: string) {
  await helpers.byKey(ids, { trim, load }, kind); // finding
  await helpers.orOwn(ids, kind, { load }); // finding
  await helpers.withDefault(ids, kind); // finding
  await helpers.rest(trim, load); // finding
  await helpers.rest(...[trim, load]); // finding
  await helpers.copied([load]); // finding
  await helpers.values({ load }); // finding
  await helpers.merged(ids, { load }, kind); // finding
  await helpers.destructured({ tasks: [load] }); // finding
  await helpers.options({ tasks: [load] }); // finding
  await helpers.hooks([{ trim }, { load }], kind); // finding
  await helpers.named({ first: { load } }, kind); // finding
  await helpers.inline([{ load }], kind); // finding
  await helpers.copiedPushClean([load]); // finding
  await helpers.pluginHandlers([{ handlers: { load } }], kind); // finding
  await helpers.restWithLimit(5, trim, load); // finding
  await helpers.runJob({ steps: [load], status: "new" }); // finding
  await helpers.optionsDefault({ tasks: [load] }); // finding
  await helpers.stateCounter({ tasks: [load], done: 0 }, { count: 0 }); // finding
  await helpers.stateNext({ tasks: [load], next: 0 }); // finding
  await helpers.contextTimeout({ handlers: { load }, timeout: 0 }, ids, kind); // finding
  await helpers.loopJobStatus([{ steps: [load], status: "new" }]); // finding
  await helpers.destructuredSteps({ steps: [load], status: "new" }); // finding
  await helpers.aliasedSteps({ steps: [load], status: "new" }); // finding
  await helpers.jobAssignPlain({ steps: [load], status: "new" }); // finding
  await helpers.jobReflectPlain({ steps: [load], status: "new" }); // finding
  await helpers.jobDefinePlain({ steps: [load], status: "new" }); // finding
  await helpers.jobDefineManyPlain({ steps: [load], status: "new" }); // finding
  await helpers.jobDynamicPlain({ steps: [load] }, "status"); // finding
  await helpers.jobReflectOtherKey({ steps: [load] }); // finding
  await helpers.storeEntryPlainWrite(ids, { user: { load } }, kind); // finding
  await helpers.member(ids, load, "run"); // finding
  await helpers.entries([load]);
  await helpers.pair({ load }, kind);
  await helpers.byStore(ids, { user: { load } }, kind); // finding
}

export async function clean(ids: string[], kind: string) {
  await helpers.byKey(ids, { trim }, kind);
  await helpers.orOwn(ids, kind);
  await helpers.withDefault(ids, kind, { trim });
  await helpers.rest(trim, trim);
  await helpers.rest(...[trim]);
  await helpers.copied([trim]);
  await helpers.values({ trim });
  await helpers.merged(ids, { trim }, kind);
  await helpers.destructured({ tasks: [trim] });
  await helpers.options({ tasks: [trim] });
  await helpers.others({ trim }, ids, kind);
  await helpers.hooks([{ trim }], kind);
  await helpers.named({ first: { trim } }, kind);
  await helpers.inline([{ trim }], kind);
  await helpers.copiedPushClean([trim]);
  await helpers.pluginHandlers([{ handlers: { trim } }], kind);
  await helpers.restWithLimit(5, trim);
  await helpers.runJob({ steps: [trim], status: "new" });
  await helpers.optionsDefault({ tasks: [trim] });
  await helpers.stateCounter({ tasks: [trim], done: 0 }, { count: 0 });
  await helpers.stateNext({ tasks: [trim], next: 0 });
  await helpers.contextTimeout({ handlers: { trim }, timeout: 0 }, ids, kind);
  await helpers.loopJobStatus([{ steps: [trim], status: "new" }]);
  await helpers.destructuredSteps({ steps: [trim], status: "new" });
  await helpers.aliasedSteps({ steps: [trim], status: "new" });
  await helpers.jobAssignPlain({ steps: [trim], status: "new" });
  await helpers.jobReflectPlain({ steps: [trim], status: "new" });
  await helpers.jobDefinePlain({ steps: [trim], status: "new" });
  await helpers.jobDefineManyPlain({ steps: [trim], status: "new" });
  await helpers.jobDynamicPlain({ steps: [trim] }, "status");
  await helpers.jobReflectOtherKey({ steps: [trim] });
  await helpers.storeEntryPlainWrite(ids, { user: { load: trim } }, kind);
  await helpers.storeMethodWrite(ids, { user: { load: trim } }, kind);
  await helpers.member(ids, trim, "run");
  await helpers.byStore(ids, { user: { load: trim } }, kind);
  await helpers.saveAll(await rows());
  await helpers.nested({ run: [trim], children: [{ run: [trim], children: [] }] }, 0);
}
