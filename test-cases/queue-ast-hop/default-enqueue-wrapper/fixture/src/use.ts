import { jobName } from "./named-str";
import { jobCfg } from "./named-cfg";
import mutatedNamed from "./mutated-named";
import mutatedDefault from "./mutated-default";
import { enqueueCfg, enqueueName } from "./wrappers";

export function run() {
  enqueueName(jobName, {});
  enqueueCfg(jobCfg, {});
  enqueueCfg(mutatedNamed, {});
  enqueueCfg(mutatedDefault, {});
}
