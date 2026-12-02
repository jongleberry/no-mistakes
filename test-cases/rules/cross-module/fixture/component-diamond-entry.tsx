import { CycleJoin, Join } from "./component-diamond";

const legacy = { "data-testid": "save" };
export const Screen = () => <Join {...legacy} />;
export const CyclicScreen = () => <CycleJoin {...legacy} />;
