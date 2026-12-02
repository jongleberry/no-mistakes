import { CycleJoin, Join } from "./component-diamond";

const legacy = { "data-testid": "save" };
export const Screen = () => <Join {...legacy} />;
export const CyclicScreen = () => <CycleJoin {...legacy} />;

const empty = {};
const shared = { ...empty, ...empty };
const props = { ...shared, ...shared };
export const SharedSpreads = () => <Join {...props} />;
