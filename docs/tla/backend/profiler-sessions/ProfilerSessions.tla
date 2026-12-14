---------------------------- MODULE ProfilerSessions ----------------------------
\* A model of the Gpu profiler: a fixed pool of Sessions, one chunk of Zone
\* entries per Session, a drain at the frame border, and a report the user reads
\* later.
EXTENDS Naturals, TLC, FiniteSets

CONSTANTS Profilers, Zones, Sessions, Frames, CAP, MaxRecordings, MaxPerPair

VARIABLES rec, chain, resume, phase, written, slot, ready,
          opened, delivered, reported, drained, budget

vars == <<rec, chain, resume, phase, written, slot, ready,
          opened, delivered, reported, drained, budget>>

None == "none"

\* An empty entry is a pair of sentinels, so every entry has the same shape.
Empty == <<None, None>>

EmptySlot == [i \in 1..CAP |-> Empty]

\* A Session belongs to no Profiler: every entry names its own Profiler and Zone,
\* which is the word the Gpu keeps.
TypeOK ==
  /\ rec \in [Frames -> {"idle", "recording", "submitted", "drained"}]
  /\ chain \in [Frames -> SUBSET Sessions]
  /\ resume \in [Frames -> Sessions \cup {"none"}]
  /\ phase \in [Sessions -> {"free", "recording", "submitted"}]
  /\ written \in [Sessions -> 0..CAP]
  /\ slot \in [Sessions -> [1..CAP -> (Profilers \X Zones) \cup {Empty}]]
  /\ ready \in [Sessions -> BOOLEAN]
  /\ opened \in [Profilers -> [Zones -> 0..MaxPerPair]]
  /\ delivered \in [Profilers -> [Zones -> 0..(MaxRecordings * MaxPerPair)]]
  /\ reported \in [Profilers -> [Zones -> 0..(MaxRecordings * MaxPerPair)]]
  /\ drained \in 0..(MaxRecordings * MaxPerPair * Cardinality(Zones))
  /\ budget \in 0..MaxRecordings

Init ==
  /\ rec = [f \in Frames |-> "idle"]
  /\ chain = [f \in Frames |-> {}]
  /\ resume = [f \in Frames |-> "none"]
  /\ phase = [s \in Sessions |-> "free"]
  /\ written = [s \in Sessions |-> 0]
  /\ slot = [s \in Sessions |-> EmptySlot]
  /\ ready = [s \in Sessions |-> FALSE]
  /\ opened = [p \in Profilers |-> [z \in Zones |-> 0]]
  /\ delivered = [p \in Profilers |-> [z \in Zones |-> 0]]
  /\ reported = [p \in Profilers |-> [z \in Zones |-> 0]]
  /\ drained = 0
  /\ budget = MaxRecordings

\* A recording starts and takes its first Session.
Reserve(f, s) ==
  /\ budget > 0
  /\ rec[f] = "idle"
  /\ phase[s] = "free"
  /\ rec' = [rec EXCEPT ![f] = "recording"]
  /\ chain' = [chain EXCEPT ![f] = {s}]
  /\ resume' = [resume EXCEPT ![f] = s]
  /\ phase' = [phase EXCEPT ![s] = "recording"]
  /\ written' = [written EXCEPT ![s] = 0]
  /\ slot' = [slot EXCEPT ![s] = EmptySlot]
  /\ ready' = ready
  /\ budget' = budget - 1
  /\ UNCHANGED <<opened, delivered, reported, drained>>

\* A Zone opens: the entry takes the next pair of queries of the Session, and
\* names the Profiler the caller passed with the handle.
Open(f, p, z) ==
  /\ rec[f] = "recording"
  /\ written[resume[f]] < CAP
  /\ opened[p][z] < MaxPerPair
  /\ LET s == resume[f] IN
       /\ slot' = [slot EXCEPT ![s][written[s] + 1] = <<p, z>>]
       /\ written' = [written EXCEPT ![s] = written[s] + 1]
       /\ opened' = [opened EXCEPT ![p][z] = opened[p][z] + 1]
  /\ UNCHANGED <<rec, chain, resume, phase, ready, delivered, reported, drained, budget>>

\* The chunk is full, so the recording takes another Session.
Chunk(f) ==
  /\ rec[f] = "recording"
  /\ written[resume[f]] = CAP
  /\ \E s \in Sessions :
       /\ phase[s] = "free"
       /\ phase' = [phase EXCEPT ![s] = "recording"]
       /\ written' = [written EXCEPT ![s] = 0]
       /\ slot' = [slot EXCEPT ![s] = EmptySlot]
       /\ chain' = [chain EXCEPT ![f] = chain[f] \cup {s}]
       /\ resume' = [resume EXCEPT ![f] = s]
       /\ UNCHANGED <<rec, ready, opened, delivered, reported, drained, budget>>

Submit(f) ==
  /\ rec[f] = "recording"
  /\ phase' = [s \in Sessions |-> IF s \in chain[f] THEN "submitted" ELSE phase[s]]
  /\ rec' = [rec EXCEPT ![f] = "submitted"]
  /\ UNCHANGED <<chain, resume, written, slot, ready, opened, delivered, reported, drained, budget>>

\* The Gpu finishes the submission that wrote the Session's timestamps.
GpuFinishes(s) ==
  /\ phase[s] = "submitted"
  /\ ~ready[s]
  /\ ready' = [ready EXCEPT ![s] = TRUE]
  /\ UNCHANGED <<rec, chain, resume, phase, written, slot, opened, delivered, reported, drained, budget>>

\* The frame border reads every Session whose results are ready and returns it.
Border ==
  /\ \E f \in Frames : rec[f] = "submitted"
  /\ LET go == {s \in Sessions : phase[s] = "submitted" /\ ready[s]}
         remain == {s \in Sessions : phase[s] = "submitted"} \ go
     IN
     /\ phase' = [s \in Sessions |-> IF s \in go THEN "free" ELSE phase[s]]
     /\ delivered' = [p \in Profilers |-> [z \in Zones |->
           delivered[p][z]
             + Cardinality({si \in go \X (1..CAP) : slot[si[1]][si[2]] = <<p, z>>})]]
     /\ drained' = drained
           + Cardinality({si \in go \X (1..CAP) : slot[si[1]][si[2]] # Empty})
     /\ slot' = [s \in Sessions |-> IF s \in go THEN EmptySlot ELSE slot[s]]
     /\ written' = [s \in Sessions |-> IF s \in go THEN 0 ELSE written[s]]
     /\ ready' = [s \in Sessions |-> IF s \in go THEN FALSE ELSE ready[s]]
     /\ chain' = [g \in Frames |-> chain[g] \ go]
     /\ rec' = [g \in Frames |->
           IF rec[g] = "submitted" /\ (chain[g] \ go) = {}
           THEN "drained" ELSE rec[g]]
     /\ UNCHANGED <<resume, opened, reported, budget>>

Report(p) ==
  /\ \E z \in Zones : reported[p][z] < delivered[p][z]
  /\ reported' = [q \in Profilers |-> IF q = p THEN delivered[q] ELSE reported[q]]
  /\ UNCHANGED <<rec, chain, resume, phase, written, slot, ready,
                  opened, delivered, drained, budget>>

Done ==
  /\ budget = 0
  /\ \A f \in Frames : rec[f] \in {"idle", "drained"}
  /\ \A s \in Sessions : phase[s] = "free"
  /\ UNCHANGED vars

Next ==
  \/ \E f \in Frames, s \in Sessions : Reserve(f, s)
  \/ \E f \in Frames, p \in Profilers, z \in Zones : Open(f, p, z)
  \/ \E f \in Frames : Chunk(f)
  \/ \E f \in Frames : Submit(f)
  \/ \E s \in Sessions : GpuFinishes(s)
  \/ Border
  \/ \E p \in Profilers : Report(p)
  \/ Done

Fairness ==
  /\ \A s \in Sessions : WF_vars(GpuFinishes(s))
  /\ WF_vars(Border)
  /\ \A p \in Profilers : WF_vars(Report(p))

Spec == Init /\ [][Next]_vars /\ Fairness

\* No two recordings ever hold the same Session.
NoAliasing == \A f, g \in Frames : f # g => chain[f] \cap chain[g] = {}

\* A Session is reset only after everything it measured was read.
NoResetWhileUnread ==
  \A s \in Sessions : phase[s] = "free" =>
      /\ written[s] = 0
      /\ \A i \in 1..CAP : slot[s][i] = Empty

\* Every entry names a Zone that the recording opened for that Profiler.
EntryWasOpened ==
  \A s \in Sessions, i \in 1..CAP :
      slot[s][i] # Empty => opened[slot[s][i][1]][slot[s][i][2]] >= 1

\* No Zone ever receives more Samples than were opened for it.
NoOverCount == \A p \in Profilers, z \in Zones : delivered[p][z] <= opened[p][z]

\* The user never sees a Sample that was not read from a Session.
ReportedNeverLeads ==
  \A p \in Profilers, z \in Zones : reported[p][z] <= delivered[p][z]

\* A reported Sample is always one that was opened for that same Zone.
NoMixup == \A p \in Profilers, z \in Zones : reported[p][z] <= opened[p][z]

NoLostSample ==
  \A s \in Sessions : ((phase[s] = "submitted") ~> (phase[s] = "free"))

\* A Session the Gpu finished is read at the next frame border, not later.
DrainAtNextBorder ==
  \A s \in Sessions :
      ((phase[s] = "submitted" /\ ready[s]) ~> (phase[s] = "free"))

UserSeesReport ==
  \A p \in Profilers, z \in Zones :
      ((delivered[p][z] > 0) ~> (reported[p][z] = delivered[p][z]))

================================================================================
