import { test } from "@playwright/test";

test("repeated helper branches stay bounded", ({ page }) => {
  const flag = true;
  const f0 = () => page.getByTestId("save");
  const f1 = () => (flag ? f0() : f0());
  const f2 = () => (flag ? f1() : f1());
  const f3 = () => (flag ? f2() : f2());
  const f4 = () => (flag ? f3() : f3());
  const f5 = () => (flag ? f4() : f4());
  const f6 = () => (flag ? f5() : f5());
  const f7 = () => (flag ? f6() : f6());
  const f8 = () => (flag ? f7() : f7());
  const f9 = () => (flag ? f8() : f8());
  const f10 = () => (flag ? f9() : f9());
  const f11 = () => (flag ? f10() : f10());
  const f12 = () => (flag ? f11() : f11());
  const f13 = () => (flag ? f12() : f12());
  const f14 = () => (flag ? f13() : f13());
  const f15 = () => (flag ? f14() : f14());
  const f16 = () => (flag ? f15() : f15());
  const f17 = () => (flag ? f16() : f16());
  const f18 = () => (flag ? f17() : f17());
  void f18();
});
