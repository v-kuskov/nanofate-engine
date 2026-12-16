// The operator's view of the dense map: how many values it holds, whether a
// drain has emptied it, and whether an index lookup names nothing. A value is
// its tag, one fresh tag per placement, so a replacement is visible in the
// state label: the map holds a new value at the same key.

const count = (seq) => Object.keys(seq).length;

const WORDS = ["No value", "One value", "Two values", "Three values", "Four values"];

const held = (v) => count(v.payload);

const liveKeys = (v) => {
  const hs = v.handles || {};
  return Object.values(hs).map((h) => h[0]);
};

const describe = (v) => {
  const n = held(v);

  if (v.phase === "draining") {
    return n === 0 ? "A drain holds nothing" : "A drain is taking values";
  }

  if (n > 0) {
    return n === 1 ? "One value held" : "Values held";
  }

  if (v.phase === "done") {
    return "No value [the drain has stopped]";
  }

  return "No value held";
};

export const title = "Placing and taking values in the dense map";

export const state = describe;

export const group = (v) => {
  if (v.phase === "draining") {
    return "Draining";
  }

  return held(v) === 0 ? "Empty" : "Holding values";
};

export const colors = {
  Empty: "orange",
  "Holding values": "teal",
  Draining: "purple",
};

export const step = (action, from, to) => {
  switch (action) {
    case "AnEntryIsPlacedUnderANewKey":
      return held(from) === 0
        ? "you place a value under a key, and the lowest free index names it"
        : "you place a value under a key the map does not hold";
    case "AnEntryIsReplacedUnderALiveKey":
      return "you place over a value [the key keeps its position, and the old value is returned]";
    case "AnEntryIsRemoved":
      return "you take a value out [the last entry fills the gap]";
    case "ARemovalOfAnIndexThatHoldsNothing":
      return "you take a value out [nothing is there]";
    case "YouAskForAValue":
      return "you look up a value [the index names one, whatever generation is carried]";
    case "YouAskForAnIndexThatHoldsNothing":
      return "you look up a value [nothing is there]";
    case "ADrainStarts":
      return held(from) === 0
        ? "you start a drain [the map holds nothing]"
        : "you start a drain";
    case "TheDrainYieldsTheLastValue":
      return held(to) === 0
        ? "the drain yields the last value"
        : "the drain yields a value [another value is left]";
    case "TheDrainIsDroppedEarly":
      return "you drop the drain early";
    case "TheDrainStops":
      return "the drain finds nothing left";
    case "TheMapIsCleared":
      return held(from) === 0 ? null : "you drop every value";
    default:
      return undefined;
  }
};
