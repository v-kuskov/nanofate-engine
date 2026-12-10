export const title = "Cooking one bundle";

export const state = (v) => {
  switch (v.phase) {
    case "start": return "Nothing read";
    case "collected": return "Configs collected";
    case "rejected": return "Refused: a root name repeats";
    case "building": return "Packing the closure";
    case "written": return "Bundle written";
    case "failed": return "Build failed, the old bundle stays";
    default: return "Config gone, the bundle is removed";
  }
};

export const step = (action) => {
  switch (action) {
    case "TheCollectPhaseReadsTheConfigs": return "the cook reads every bundle config";
    case "TheCollectPhaseRejectsADuplicateName": return "a root name repeats, so the cook refuses [before any write]";
    case "YouBeginTheBuild": return "the roots become the first requests";
    case "AnAssetIsPacked": return "an asset is packed [what it asks for joins the one map]";
    case "AnAssetFails": return "an asset fails, so the bundle fails";
    case "TheBundleIsWritten": return "nothing is pending, so the bundle is written";
    case "TheConfigLeavesTheProject": return "the bundle config leaves the project, so its file goes";
    case "Done": return "nothing more happens";
    default: return undefined;
  }
};
