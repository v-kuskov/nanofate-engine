export const title = "Gpu profiler: one Zone from recording to report";

const total = (f) =>
  Object.values(f).reduce(
    (sum, inner) => sum + Object.values(inner).reduce((a, b) => a + b, 0),
    0,
  );

export const state = (v) => {
  const recs = Object.values(v.rec);
  const phases = Object.values(v.phase);
  const ready = Object.values(v.ready).filter(Boolean).length;
  const pending = phases.filter((p) => p === "submitted").length;
  const delivered = total(v.delivered);
  const reported = total(v.reported);
  if (recs.some((r) => r === "recording")) return "Recording a Zone";
  if (pending > 0 && ready > 0) return "Measured, waiting for the drain";
  if (pending > 0) return "Waiting for the Gpu";
  if (delivered > reported) return "Read, waiting for the report";
  if (reported > 0) return "Reported";
  return "Idle";
};

export const step = (action) => {
  if (action.startsWith("Reserve")) return "you open the first Zone of a Profiler";
  if (action.startsWith("Open")) return "you open another Zone";
  if (action.startsWith("Chunk")) return "the chunk is full, another chunk is taken";
  if (action.startsWith("Submit")) return "the recording is submitted";
  if (action.startsWith("GpuFinishes")) return "the Gpu finishes the work";
  if (action.startsWith("Border")) return "a frame border reads what is ready";
  if (action.startsWith("Report")) return "you read the report";
  return null;
};
