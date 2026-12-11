// The operator's view of the dense pool: whether it holds a value, whether a key
// is still free, whether a drain runs, and whether it has stopped.
// Two keys under a ceiling of two, so "Every key taken" is the full pool.

const held = (v) => v.live.length;

const describe = (v) => {
  if (v.refused) {
    return "Stopped: no key is free";
  }

  if (v.draining) {
    return "A drain is taking the values";
  }

  if (held(v) === 0) {
    return "No value held";
  }

  return held(v) === 2 ? "Every key taken" : "Values held";
};

export const title = "Holding values in a dense pool";

export const state = describe;

export const group = (v) => {
  if (v.refused) {
    return "Stopped";
  }

  return v.draining ? "Draining" : "Holding";
};

export const colors = {
  Holding: "teal",
  Draining: "orange",
  Stopped: "pink",
};

export const step = (action, from, to) => {
  switch (action) {
    case "AnInsertTakesTheLowestFreeKey":
      return held(from) === 0
        ? "you insert a value, and the lowest free key names it"
        : "you insert a value [one key is still free], and the last free key names it";
    case "AnInsertRefusesPastTheCeiling":
      return "you insert a value [no key is free], so the pool stops";
    case "AValueIsTakenOutAndTheLastEntryFillsTheGap":
      return "you take a value out [the last entry fills the gap]";
    case "AValueIsTakenOutOfTheLastPosition":
      return "you take a value out of the last position";
    case "AValueIsReplacedInPlace":
      // A value is its key, so a replacement keeps every column the model holds.
      return null;
    case "ThePoolIsCleared":
      return "you drop every value";
    case "YouAskForADrain":
      return held(from) === 0
        ? "you ask for a drain [the pool holds nothing]"
        : "you ask for a drain";
    case "TheDrainYieldsTheLastValue":
      return to.live.length === 0
        ? "the drain yields the last value"
        : "the drain yields a value [another value is left]";
    case "TheDrainStops":
      return "the drain stops [no value is left]";
    case "TheDrainIsDropped":
      return "you drop the drain early";
    case "Done":
      return "nothing more happens";
    default:
      return undefined;
  }
};
