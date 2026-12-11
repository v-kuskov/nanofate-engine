export const title = "One Debug cook of one Bundle";

export const state = (v) => {
  if (v.phase === "cooking") return "Cooking";
  if (v.phase === "committed") return "Committed";
  if (v.phase === "done") return "Done";
  if (v.record === "dirty") return "Ready [the last cook did not finish]";
  if (v.record === "untrusted") return "Ready [no usable record]";
  return "Ready";
};

export const group = (v) => {
  if (v.phase === "cooking") return "Cooking";
  if (v.phase === "committed") return "Committed";
  if (v.phase === "done") return "Done";
  return "Idle";
};

export const colors = { Idle: "blue", Cooking: "orange", Committed: "yellow", Done: "teal" };

export const step = (action, from, to) => {
  switch (action) {
    case "Start": return "you start a cook";
    case "Commit": return "every member is settled, so the record commits";
    case "Sweep": return "the files that no member needs go";
    case "Crash":
      return to === "Ready" ? "the cook dies after the record commits" : "the cook dies";
    case "Reset": return "you come back later";
    case "ChangeSource": return "you edit a source file";
    case "Corrupt": return "the record is deleted or corrupted";
    case "Keep": return "a member is current, so it is kept";
    case "PackOk": return "a member packs and its file lands";
    case "PackFail": return "a member fails to pack";
    default: return null;
  }
};
