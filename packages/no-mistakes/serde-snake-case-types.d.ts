export type SerdeSnakeCaseKey<Key extends string> = Key extends `${infer Head}${infer Tail}`
  ? Head extends Lowercase<Head>
    ? `${Head}${SerdeSnakeCaseKey<Tail>}`
    : `_${Lowercase<Head>}${SerdeSnakeCaseKey<Tail>}`
  : Key;

/** Recursive object shape serialized by serde with snake_case keys. String index keys are data and stay unchanged. */
export type SerdeSnakeCase<Value> = Value extends readonly (infer Item)[]
  ? SerdeSnakeCase<Item>[]
  : Value extends object
    ? {
        [
          Key in keyof Value as Key extends string
            ? string extends Key
              ? Key
              : SerdeSnakeCaseKey<Key>
            : Key
        ]: SerdeSnakeCase<Value[Key]>;
      }
    : Value;
