type LazyComponent<T> = T;
export const LazyMyBadge: LazyComponent<typeof import("./src/MyBadge.vue")["default"]>;
declare module "vue" {
  export interface GlobalComponents {
    MyBadge: typeof import("./src/MyBadge.vue")["default"];
  }
}
