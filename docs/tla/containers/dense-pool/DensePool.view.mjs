// The operator's view of the dense pool: whether it holds a value, whether a key
// is still free, whether a drain runs, and whether the last insert was refused.
// A refusal keeps the pool usable, so a refused state is not a stopped state.

const held = (v) => v.live.length;

const describe = (v) => {
  const suffix = v.refused ? " [the pool refused and kept its state]" : "";

  if (v.draining) {
    return "A drain is taking the values";
  }

  if (held(v) === 0) {
    return "No value held" + suffix;
  }

  return (held(v) === 2 ? "Every key taken" : "Values held") + suffix;
};

const plain = (v) => describe(v).replace(/ \[.*\]$/, "");

export const title = "Holding values in a dense pool";

export const state = describe;

export const group = (v) => {
  if (v.refused) {
    return "Refused, still usable";
  }

  return v.draining ? "Draining" : "Holding";
};

export const colors = {
  Holding: "teal",
  Draining: "orange",
  "Refused, still usable": "pink",
};

export const step = (action, from, to) => {
  switch (action) {
    case "AnInsertTakesTheLowestFreeKey":
      return held(from) === 0
        ? "you insert a value, and the lowest free key names it"
        : "you insert a value [one key is still free], and the last free key names it";
    case "AnInsertRefusesPastTheCeiling":
      return "you insert a value [no key under the ceiling is free], the pool returns Err and keeps its state";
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
    default:
      return undefined;
  }
};
