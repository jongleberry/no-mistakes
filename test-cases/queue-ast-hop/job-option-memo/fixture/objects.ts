const first = { ...second, priority: 1 };
const second = { ...first, attempts: 1 };

const template = alias;
const alias = template;
const withoutOptions = {};

const computed = "dynamic";
const memberMethods = {
  [computed]() {},
  other() {},
  opts() {},
  removeOnComplete: {
    count() {},
    other() {},
  },
  removeOnComplete() {},
  removeOnFail() {},
};
