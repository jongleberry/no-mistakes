const FLAG = true;
const NEG = -1;
const HOME = `/home`;
const ROUTES: Record<string, string> = { 0: '/home', 1: '/a', true: '/b' };
const DEEP = { a: { b: { c: { d: { e: '/x' } } } } };
const BAD_PROTO = { ['__proto__']: '/x' };

export async function helperEmptyObj(page: any, opts: { label?: string } = {}) {
  const label = opts?.label ?? 'Go';
  await page.getByText(label).click();
}

export async function helperBadObjDefault(page: any, { a = 'x' } = { a: 'y' }) {
  await page.getByText(a).click();
}

export async function helperNested(page: any, cfg: { nested: { label: string } }) {
  const label = cfg.nested.label;
  await page.getByText(label).click();
}

export async function helperReturnBool(page: any) {
  await page.goto(ROUTES[0]);
  return FLAG;
}

export async function helperReadStaticMember(page: any) {
  const _n = NEG;
  const _alt = ROUTES[1];
  const _flag = ROUTES[true];
  const _t = typeof 'x';
  const _or = 'a' || 'b';
  const _and = true && 'ok';
  const _u = undefined ?? 'ok';
  const _eq1 = 1 === 1;
  const _eq2 = 1 !== 2;
  const _eq3 = true === true;
  const _eq4 = undefined === undefined;
  const _eq5 = 1 === ('1' as any);
  const _add = 1 + 2;
  const _sub = 2 - 1;
  const _gt = 2 > 1;
  const _inline = ({ home: '/home' })['home'];
  const _opt1 = undefined?.x;
  const _opt2 = 'abc'?.length;
  console.log(_n, _alt, _flag, _t, _or, _and, _u, _eq1, _eq2, _eq3, _eq4, _eq5, _add, _sub, _gt, _inline, _opt1, _opt2);
  await page.goto(HOME);
}

export async function helperReadDeep(page: any) {
  await page.goto(DEEP['a']);
}

export async function helperReadProto(page: any) {
  await page.goto(BAD_PROTO['__proto__']);
}

export async function helperOptionalOnBox(page: any) {
  const box = { p: page };
  const x = box?.p;
  console.log(x);
}

export async function helperOptionalEscaped(page: any, mutate: (v: any) => void) {
  const esc = { label: 'x' };
  mutate(esc);
  const el = esc?.label;
  console.log(el);
  await page.goto('/home');
}
