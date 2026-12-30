function extra() { return {"^alias$":"<rootDir>/added.js"}; }
export default { moduleNameMapper: {...extra(), "^other$":"<rootDir>/known.js"} };
