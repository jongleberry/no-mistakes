export function dye(n: number) {}
export function unrelated(box: Pick<typeof import("./other"), "dye">) { box.dye(6); }

type NotSelected = Pick<typeof import("../lib/ink"), "Paint"> & { dye: typeof dye };
function separate(value: NotSelected) { value.dye(7); }

const local = { dye };
function substituted(box: Pick<typeof local, "dye">) { box.dye(8); }
interface Unrelated { dye(n: number): void }
function sameShape(box: Unrelated) { box.dye(9); }
type Nested = { reset(): void; tools: Unrelated };
function nested(box: Nested) { box.tools.dye(10); }
function destructured({ tools }: Nested) { tools.dye(11); }
