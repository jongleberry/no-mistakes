import { alerts } from "./jobs";
test("send alert", () => alerts.add("send", {}));
