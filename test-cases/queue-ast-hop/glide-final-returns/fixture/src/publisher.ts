import { alias } from "./alias";
import workspace from "./workspace";
import { relative } from "./relative";
import { required } from "./required";
alias().publish("created", {});
workspace().publish("created", {});
relative().publish("created", {});
required().publish("created", {});
