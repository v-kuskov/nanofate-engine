export const title = "Draining the requests of one Bundle";

const count = (f) => Object.values(f).reduce((a, b) => a + b, 0);

const doubled = (v) =>
  Object.entries(v.parts)
    .filter(([, n]) => n > 1)
    .map(([id]) => id)
    .sort();

const named = (ids) =>
  ids.length === 1 ? "Asset " + ids[0] + " holds two parts" : "Assets " + ids.join(" and ") + " hold two parts";

export const state = (v) => {
  const twice = doubled(v);
  if (v.phase === "start") return "The Roots pack";
  if (twice.length) return named(twice);
  if (v.phase === "drained") return "Every id holds its part";
  return count(v.inFlight) > 0 ? "Tasks pack the requests" : "The drain waits for a request";
};

export const group = (v) => {
  if (v.phase === "start") return "Packing";
  if (doubled(v).length) return "Broken";
  return v.phase === "drained" ? "Drained" : "Draining";
};

export const colors = { Packing: "teal", Draining: "blue", Drained: "purple", Broken: "orange" };

export const step = (action) => {
  switch (action) {
    case "ARootAssetAnswersItsId": return "a Root Asset answers its id [and asks for what it needs]";
    case "TheDrainTakesARequest": return "the drain gives a request to a Task";
    case "TheDrainDropsARequest": return "the drain drops a request [a finished part answers it]";
    case "ATaskRequestsAnId": return "a Task asks for an id that it needs";
    case "ATaskSettles": return "a Task answers its request with a part";
    case "TheDrainEnds": return "no request pends and no Task packs one, so the drain ends";
    case "Done": return "nothing more happens";
    default: return undefined;
  }
};
