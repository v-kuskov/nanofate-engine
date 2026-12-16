export const title = "One Executor and its Shutdown";

export const state = (v) => {
  if (v.phase === "joined") return "Joined";
  if (v.phase === "stopping") return "Stopping";
  if (Object.values(v.how).includes("running")) return "Running a task";
  if (Object.values(v.how).includes("queued")) return "Tasks queued";
  return "Running, no tasks";
};

export const group = (v) => {
  if (v.phase === "joined") return "Joined";
  if (v.phase === "stopping") return "Stopping";
  return "Running";
};

export const colors = { Running: "blue", Stopping: "orange", Joined: "teal" };

export const step = (action, from, to) => {
  switch (action) {
    case "Spawn": return "you spawn a task";
    case "Start": return "a worker starts a task";
    case "Finish": return "a task finishes";
    case "Stop": return "you drop the executor";
    case "Cancel": return "shutdown drops a queued task";
    case "Join": return "every task is settled, so the executor joins its workers";
    case "Done": return "you come back later";
    default: return null;
  }
};

