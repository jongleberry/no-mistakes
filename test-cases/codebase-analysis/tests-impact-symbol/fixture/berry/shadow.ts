import type { Berry } from ".";

function identity<Berry>(value: Berry): Berry {
  return value;
}
