// The operator's view of the sparse map: whether it holds a value, whether the
// operator is walking it, and whether it is gone. A lookup and a placement over
// a value change nothing the operator can see, so they stay inside the label of
// the map itself. The map addresses two indices here, so one occupancy word
// covers both, and the columns end at two different lengths once both indices
// are placed.

const content = (v) =>
  v.occ.length === 0 ? "The map holds nothing" : "The map holds values";

export const title = "A side table under the caller's handles";

export const state = (v) => {
  if (v.dropped) {
    return "The map is dropped";
  }

  if (v.report.kind !== "none") {
    return "You walk every value";
  }

  return content(v);
};

export const group = (v) => {
  if (v.dropped) {
    return "Gone";
  }

  if (v.report.kind !== "none") {
    return "Walking";
  }

  return content(v);
};

export const colors = {
  "The map holds nothing": "tan",
  "The map holds values": "teal",
  Walking: "purple",
  Gone: "pink",
};

export const step = (action, from, to) => {
  switch (action) {
    case "YouPlaceIntoAHole":
      return "you place a value under a handle";
    case "YouPlaceOverAValue":
      return "you place over a value";
    case "YouTakeTheValueOut":
      return to.occ.length === 0
        ? "you take the last value away"
        : "you take a value away [other values stay]";
    case "YouAskForAValue":
      return "you look up a value";
    case "YouAskForAnIndexThatHoldsNothing":
      return "you look up a value [nothing is there]";
    case "YouTakeAwayAHandleThatNamesNothing":
      return null;
    case "YouEmptyTheMap":
      return "you empty the map";
    case "YouWalkTheMap":
      return "you read every value";
    case "YouDrainTheMap":
      return "you take every value out";
    case "YouDropTheDrainEarly":
      return "you stop taking values out";
    case "YouDropTheMap":
      return "the map is dropped";
    case "Done":
      return "nothing more happens";
    default:
      return undefined;
  }
};
