import { wrapped, extended, marked, shadowed } from "./helpers";
import plain, { clean, legacy, renamed as alias, old as previous, choice, both, computed, merged, changed } from "./helpers";
import tagged, { conditional } from "./other";
import { clean as viaBarrel, legacy as viaOldBarrel } from "./barrel";
import { clean as viaPath, legacy as viaOldPath } from "@local/helpers";
import { clean as viaPackage, legacy as viaOldPackage } from "@example/props";
import { missing } from "./missing";

const Tab = (props: object) => <button {...props} />;

export const View = (flag: boolean) => <>
  <Tab {...clean("a")} />
  <Tab {...plain()} />
  <Tab {...alias("b")} />
  <Tab {...viaBarrel("c")} />
  <Tab {...viaPath("d")} />
  <Tab {...viaPackage()} />
  <Tab {...choice(flag)} />
  <Tab {...(flag ? clean("e") : {})} />
  <Tab {...legacy()} />
  <Tab {...tagged()} />
  <Tab {...previous()} />
  <Tab {...viaOldBarrel()} />
  <Tab {...viaOldPath()} />
  <Tab {...viaOldPackage()} />
  <Tab {...conditional(flag)} />
  <Tab {...(flag ? legacy() : tagged())} />
  <Tab {...computed("key")} />
  <Tab {...merged({})} />
  <Tab {...changed()} />
  <Tab {...missing()} />
  <Tab {...both(flag)} />
  <Tab {...(flag ? legacy() : {})} />
  <Tab {...wrapped()} />
  <Tab {...extended()} />
  <Tab {...(flag && wrapped())} />
  <Tab {...marked()} />
  <Tab {...shadowed(legacy)} />
</>;
