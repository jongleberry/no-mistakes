import { Setting } from "@app/settings";

export class Page extends Setting {
  constructor() {
    super({ key: "super" });
  }
}

export const tagged = Setting`key`;
export const reflected = Reflect.construct(Setting, [{ key: "reflect" }]);
export const passed = register(Setting, { key: "passed-along" });
export const optional = Setting?.({ key: "optional-call" });
export const built = factory(Setting)({ key: "returned" });
