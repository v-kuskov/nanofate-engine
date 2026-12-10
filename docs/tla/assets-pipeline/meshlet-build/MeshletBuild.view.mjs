export const title = "Building the meshlets of one detail level";

export const state = (v) => {
  switch (v.phase) {
    case "start": return "Nothing built";
    case "grouped": return "Triangles grouped";
    case "split": return "Splitting an oversized group";
    case "packing": return "Packing meshlets";
    case "packed": return "Level packed";
    default: return "Level skipped";
  }
};

export const step = (action) => {
  switch (action) {
    case "TheGroupsArrive": return "meshoptimizer groups the triangles";
    case "SplitAnOversizedGroup": return "a group is over the budget, so it splits in half";
    case "PackAPart": return "a group becomes one meshlet [its window is the vertices its triangles use]";
    case "StripifyFails": return "meshoptimizer rejects a strip, so the level is rolled back";
    case "TheLevelIsPacked": return "every group has its meshlet";
    case "Done": return "nothing more happens";
    default: return undefined;
  }
};
