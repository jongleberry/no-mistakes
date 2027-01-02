import { open } from "./wrapper";
import { connect } from "./alias";
import { plain } from "./plain";
const store = plain();
store.tags.add(id);
const local = open();
local.mail.add("send", {});
const remote = connect();
remote.mail.add("send", {});
