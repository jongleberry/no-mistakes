import service, { shared, channels } from "./barrel";
import * as api from "./barrel";

service.q.add("default-instance", {});
shared.q.add("re-exported", {});
api.default.q.add("namespace-default", {});
channels.mail.add("namespace-queue", {});
api.channels.mail.add("nested-namespace", {});
