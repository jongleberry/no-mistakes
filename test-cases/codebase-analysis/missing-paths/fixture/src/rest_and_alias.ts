const source = { a: 1, b: 2, c: 3 };
const values = [1, 2, 3];
namespace N {
  export const B = 1;
}
export const { a, ...rest } = source;
export const [first, ...others] = values;
export import A = N.B;
