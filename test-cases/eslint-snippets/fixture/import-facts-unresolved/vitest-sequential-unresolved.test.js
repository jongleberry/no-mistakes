const specifier = getModule();
const fallback = getFallback();

const seqRunner = (0, require(specifier));
seqRunner.test.sequential("seq-init", () => {});

const plainRunner = require(specifier);
plainRunner.test.sequential("plain-init", () => {});

const chained = (0, seqRunner).test;
chained.sequential("chained-seq", () => {});

let reassigned = require("vitest");
reassigned = fallback;
const reassignedAlias = (0, reassigned);
reassignedAlias.test.sequential("reassigned-seq", () => {});

let dynamicLet = require(specifier);
const dynamicAlias = (0, dynamicLet);
dynamicAlias.test.sequential("dynamic-let-seq", () => {});

const staticOther = (0, require("other-pkg"));
staticOther.test.sequential("static-other", () => {});

const cyclicA = (0, cyclicB);
const cyclicB = (0, cyclicA);
cyclicA.test.sequential("cyclic", () => {});

const staticVitest = (0, require("vitest"));
staticVitest.test.sequential("static-vitest", () => {});

plainRunner.test.each([1]).sequential("unresolved-builder", () => {});
staticOther.test.each([1]).sequential("unrelated-builder", () => {});
