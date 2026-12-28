import { test } from "bun:test";
function run0(x: number) { return import("./diamond"); }
function run1(x: number) { return x ? run0(0) : run0(1); }
function run2(x: number) { return x ? run1(0) : run1(1); }
function run3(x: number) { return x ? run2(0) : run2(1); }
function run4(x: number) { return x ? run3(0) : run3(1); }
function run5(x: number) { return x ? run4(0) : run4(1); }
function run6(x: number) { return x ? run5(0) : run5(1); }
function run7(x: number) { return x ? run6(0) : run6(1); }
function run8(x: number) { return x ? run7(0) : run7(1); }
function run9(x: number) { return x ? run8(0) : run8(1); }
function run10(x: number) { return x ? run9(0) : run9(1); }
function run11(x: number) { return x ? run10(0) : run10(1); }
function run12(x: number) { return x ? run11(0) : run11(1); }
function run13(x: number) { return x ? run12(0) : run12(1); }
function run14(x: number) { return x ? run13(0) : run13(1); }
function run15(x: number) { return x ? run14(0) : run14(1); }
function run16(x: number) { return x ? run15(0) : run15(1); }
function run17(x: number) { return x ? run16(0) : run16(1); }
function run18(x: number) { return x ? run17(0) : run17(1); }
function run19(x: number) { return x ? run18(0) : run18(1); }
function run20(x: number) { return x ? run19(0) : run19(1); }
function run21(x: number) { return x ? run20(0) : run20(1); }
function run22(x: number) { return x ? run21(0) : run21(1); }
function run23(x: number) { return x ? run22(0) : run22(1); }
function run24(x: number) { return x ? run23(0) : run23(1); }
test("nested", () => run24(1));
