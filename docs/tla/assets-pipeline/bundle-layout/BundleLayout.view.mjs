export const title = "Building the layout of one Bundle";

export const state = (v) => {
  switch (v.phase) {
    case "start": return "Nothing packed";
    case "packing": return "Packing the members";
    case "refused": return "Refused: a name repeats";
    default: return "Bundle written";
  }
};

export const group = (v) => {
  switch (v.phase) {
    case "start":
    case "packing": return "Packing";
    case "refused": return "Refused";
    default: return "Written";
  }
};

export const colors = { Packing: "teal", Refused: "orange", Written: "purple" };

export const step = (action, from, to) => {
  switch (action) {
    case "AnAssetIsPacked": return "a member is packed";
    case "TheLayoutIsBuilt":
      return to.phase === "refused"
        ? "the layout refuses [two parts share one name]"
        : "the layout is built";
    case "Done": return "nothing more happens";
    default: return undefined;
  }
};
