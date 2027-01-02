function makeClass() {
  return class {
    constructor(public color: string) {}
  };
}

export const Paint = makeClass();
export default Paint;
