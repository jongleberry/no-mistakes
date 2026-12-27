import { test } from "@playwright/test";

const ci = Boolean(process.env.CI);
declare const wrap: (x: unknown) => unknown;
declare const tag: (s: TemplateStringsArray, x: unknown) => unknown;
declare class Box {
  constructor(x: unknown);
}

if (ci) {
  test.describe.configure({ mode: ci ? "parallel" : "serial" });
  (() => {
    if (ci) return test.describe.configure({ mode: ci ? "parallel" : "serial" });
  })();
  try {
    if (ci) throw test.describe.configure({ mode: ci ? "parallel" : "serial" });
  } catch {}
  const assigned = test.describe.configure({ mode: ci ? "parallel" : "serial" });
  void assigned;
  if (test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown as boolean) {}
  while (test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown as boolean) {
    break;
  }
  do {} while (test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown as boolean);
  for (const x of (test.describe.configure({ mode: ci ? "parallel" : "serial" }), [])) {
    void x;
  }
  for (const k in (test.describe.configure({ mode: ci ? "parallel" : "serial" }), {})) {
    void k;
  }
  for (test.describe.configure({ mode: ci ? "parallel" : "serial" }); false; ) {}
  for (; test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown as boolean; ) {
    break;
  }
  switch (test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown) {
    default:
      break;
  }
  void test.describe.configure({ mode: ci ? "parallel" : "serial" });
  async function runAsync() {
    if (ci) await test.describe.configure({ mode: ci ? "parallel" : "serial" });
  }
  void runAsync();
  void (test.describe.configure({ mode: ci ? "parallel" : "serial" }), 0);
  void ((test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown) === 0);
  void [test.describe.configure({ mode: ci ? "parallel" : "serial" })];
  void { a: test.describe.configure({ mode: ci ? "parallel" : "serial" }) };
  void { ...(test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown as object) };
  void `${test.describe.configure({ mode: ci ? "parallel" : "serial" })}`;
  void tag`${test.describe.configure({ mode: ci ? "parallel" : "serial" })}`;
  void new Box(test.describe.configure({ mode: ci ? "parallel" : "serial" }));
  void wrap(test.describe.configure({ mode: ci ? "parallel" : "serial" }));
  void (test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown as { x: unknown }).x;
  void (test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown as unknown[])[0];
  void ((test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown) && true);
  void ((test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown) ? 1 : 0);
  let out: unknown;
  out = test.describe.configure({ mode: ci ? "parallel" : "serial" });
  void out;
}
