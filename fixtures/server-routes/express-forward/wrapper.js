import { chosen as selected, loop } from "./aliases";
module.exports = (req, res, next) => {
  const dispatch = flag ? selected : loop;
  dispatch(req, res, next);
};
