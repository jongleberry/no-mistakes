const make = () => () => "/users";
namespace Internal {
  export const make = () => () => "/internal";
}
export const buildPath = make();
