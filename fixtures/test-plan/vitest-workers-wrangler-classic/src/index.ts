import { greeting } from "./helper";

export default {
  async fetch(): Promise<Response> {
    return new Response(greeting());
  },
};
