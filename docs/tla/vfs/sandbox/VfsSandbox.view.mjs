export const title = "A Directory Source decides one path";

const landing = {
  "inside-file": "a file inside the root",
  "inside-dir": "a directory inside the root",
  "outside-file": "a file outside the root",
  "nothing-inside": "nothing inside the root",
  "nothing-behind-escape": "nothing behind an escaping link",
};

const answer = {
  ok: "Served",
  "not-found": "Nothing there",
  refused: "Refused",
  "not-a-directory": "A file, not a directory",
  "is-a-directory": "A directory, not a file",
};

export const state = (v) => {
  switch (v.phase) {
    case "chosen": return "A path is named";
    case "resolving": return "Resolving the components";
    case "resolved": return "Resolved: " + landing[v.landed];
    default: return answer[v.answer] ?? "Answered";
  }
};

export const group = (v) => {
  switch (v.phase) {
    case "chosen": return "Naming";
    case "resolving": return "Resolving";
    case "resolved": return "Resolved";
    default: return "Answering";
  }
};

export const colors = { Naming: "teal", Resolving: "blue", Resolved: "yellow", Answering: "purple" };

// Every pair of states below receives one label, so one arrow means one outcome.
const outcome = (from, to) => {
  switch (from.landed + " " + to.answer) {
    case "inside-file ok": return "the source serves the file";
    case "inside-file not-a-directory": return "the source answers not-a-directory";
    case "inside-file refused": return "the source refuses: it takes no writes";
    case "inside-dir ok": return "the source lists the directory";
    case "inside-dir is-a-directory": return "the source answers is-a-directory";
    case "inside-dir refused": return "the source refuses: it takes no writes";
    case "outside-file refused": return "the source refuses: the target leaves the root";
    case "nothing-inside not-found": return "the source finds nothing";
    case "nothing-inside ok": return "the source takes the name itself, inside the root";
    case "nothing-inside refused": return "the source refuses: it takes no writes";
    case "nothing-behind-escape not-found": return "the source finds nothing";
    case "nothing-behind-escape ok": return "the source creates the name outside the root";
    case "nothing-behind-escape refused": return "the source refuses: the parent leaves the root";
    case "outside-file ok": return "the source follows the link and serves it";
    default: return "the source answers";
  }
};

export const step = (action, from, to) => {
  switch (action) {
    case "YouAskForALoad": return "you ask for a load";
    case "YouAskForAListing": return "you ask for a listing";
    case "YouAskForASave": return "you ask for a save";
    case "TheComponentsResolve": return "every component resolves: it lands on " + landing[to.landed];
    case "TheSourceAnswers": return outcome(from, to);
    case "Done": return null;
    default: return undefined;
  }
};
