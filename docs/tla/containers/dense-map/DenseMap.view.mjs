// The operator's view of the dense map: how many values it holds, whether the
// table keeps its slots once the last value leaves, and whether a drain has
// stopped. MIN_SLOTS = 8, so a table that has grown holds 8 slots.

const count = (seq) => Object.keys(seq).length;

const WORDS = ["No value", "One value", "Two values", "Three values", "Four values"];

const held = (v) => count(v.payload);

const describe = (v) => {
  const n = held(v);

  if (n > 0) {
    return WORDS[n];
  }

  if (v.tableLen === 0) {
    return "No value, no table";
  }

  if (v.phase === "done") {
    return "No value [the drain has stopped]";
  }

  return "No value [the table keeps its slots]";
};

export const title = "Placing and taking values in the dense map";

export const state = describe;

export const group = (v) => {
  if (held(v) === 0) {
    return v.tableLen === 0 ? "Before the first value" : "Empty";
  }

  return "Holding values";
};

export const colors = {
  "Before the first value": "tan",
  Empty: "orange",
  "Holding values": "teal",
};

// A clear is one universal reset rather than a shape of the map, so the chart
// leaves it out.
export const step = (action, from, to) => {
  switch (action) {
    case "AnEntryIsPlacedUnderANewKey":
      if (held(from) === 0) {
        return from.tableLen === 0
          ? "you place a value under a key, and the table is grown to 8 slots"
          : "you place a value under a key [the table keeps its slots]";
      }
      return "you place a value under a key the map does not hold";
    case "AnEntryIsReplacedUnderALiveKey":
      return "you place a value under a key the map holds [the value stays where it sits]";
    case "AnEntryIsRemoved":
      return "you take a value out [the last value moves into the gap]";
    case "ADrainStarts":
      // A drain over an empty map yields nothing and stops at once, which is
      // one more "no value" state rather than a shape of the map.
      return held(from) === 0 ? null : "you start a drain";
    case "TheDrainYieldsTheLastEntry":
      return "the drain yields the last value, with its handle";
    case "TheDrainIsDroppedEarly":
      return "you drop the drain before it finishes";
    case "TheDrainStops":
      return "the drain finds nothing left";
    case "TheMapIsCleared":
      return null;
    default:
      return undefined;
  }
};
