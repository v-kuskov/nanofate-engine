// The operator's view of the occupancy walk: which word of the column the walk
// holds, and how much of that word it has given. A word is one occupancy word of
// W slots; the walk reports the slots it holds, ascending, one step each.

const ORD = ["first", "second", "third", "fourth", "fifth", "sixth"];

const bitsOf = (v) => (Array.isArray(v.bits) ? v.bits : Object.values(v.bits));

const wordAt = (v, k) => v.words[k] || [];

// The slots the walk has already given from the word it holds.
const given = (v) => wordAt(v, v.cursor).length - bitsOf(v).length;

const ordinal = (k) => ORD[k - 1] || String(k) + "th";

const slots = (n) => (n === 1 ? "1 slot" : n + " slots");

const describe = (v) => {
  if (v.done) {
    return "The walk has ended";
  }

  if (v.cursor === 0) {
    return "The walk has not started";
  }

  const word = ordinal(v.cursor);

  return bitsOf(v).length === 0
    ? "The walk has given every slot in the " + word + " word"
    : "The walk has given " + slots(given(v)) + " in the " + word + " word";
};

export const title = "Walking the occupancy words for the slots they hold";

export const state = describe;

export const group = (v) => {
  if (v.done) {
    return "Walked";
  }

  if (v.cursor > 0 && bitsOf(v).length === 0) {
    return "Between words";
  }

  return "Walking";
};

export const colors = {
  Walking: "teal",
  "Between words": "blue",
  Walked: "purple",
};

export const step = (action, from, to) => {
  switch (action) {
    case "TheWalkReportsTheLowestSetBit":
      return bitsOf(to).length === 0
        ? "the walk gives you the last slot of the word"
        : "the walk gives you the next slot";
    case "TheWalkTakesTheNextWord":
      return bitsOf(to).length === 0
        ? "the walk takes the " + ordinal(to.cursor) + " word [that word holds no slot]"
        : "the walk takes the " + ordinal(to.cursor) + " word";
    case "TheWalkEnds":
      return "no word is left, so the walk ends";
    case "Done":
      return "nothing more happens";
    default:
      return undefined;
  }
};
