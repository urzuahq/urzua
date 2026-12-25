---------------------------- MODULE Lifecycle ----------------------------
(***************************************************************************)
(* The record lifecycle of this repository (MILE-382), checked with        *)
(* everystate 0.4.5:  everystate -config <scope>.cfg Lifecycle.tla         *)
(* Driven by rust/crates/urzua-cli/tests/lifecycle_model.rs.               *)
(*                                                                         *)
(* REVIEW RULE: removing or loosening an invariant, or raising a bound in  *)
(* a .cfg beside this file, needs an independent review that says so       *)
(* explicitly. A pass covers only this spec at the bounds its .cfg states. *)
(*                                                                         *)
(* Three layers, kept apart so no invariant holds by construction:         *)
(*  1. The declared tables, copied from .urzua/config.yaml. The test       *)
(*     lifecycle_spec_agrees_with_config fails when they disagree.         *)
(*  2. The modelled checks, each written from the spec or ADR it cites:    *)
(*     what status.transition-allowed admits, what the agent gate in       *)
(*     harness/gate.rs refuses, what fix --apply writes, and what          *)
(*     narrative-field.stale reports. An actor may attempt any move; a     *)
(*     move is applied only through these checks. A broken variant         *)
(*     (Variant /= "none") mutates a check, never a declared table.        *)
(*  3. The invariants, which read the declared tables directly.            *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS
    AdrRecs, RfcRecs, SpecRecs, MileRecs, BugRecs, CondRecs, \* records per type
    Items,          \* Done means items per milestone
    BlockHolders,   \* records whose Blocked-on may be set
    Variant,        \* "none", or the broken variant under test
    AnyStart,       \* TRUE only to conform revision-log history (enables Reset)
    GateTable,      \* "declared" (this repository's gates) or "fixture" (FixtureGated)
    WitnessType, WitnessStatus  \* the status a reachability run looks for

VARIABLES
    status,     \* record -> its Status, or Absent before it is filed
    items,      \* milestone -> item -> ItemStates
    evidence,   \* bug -> its Realized-by evidence
    blockedOn,  \* holder -> the record its Blocked-on names, or None
    stale,      \* the holders narrative-field.stale reports
    verdict,    \* delivery record -> the status.delivery-agreement variant
    last        \* the status moves the last step applied

vars == <<status, items, evidence, blockedOn, stale, verdict, last>>

Absent == "absent"
None == "none"
Agent == "agent"
Maintainer == "maintainer"
Fix == "fix"
Persons == {Agent, Maintainer}
\* "superseded" is an item waived with the category the type's supersession
\* names; "waived" is an item waived with any other.
ItemStates == {"open", "specified", "delivered", "waived", "superseded"}
EvidenceStates == {"none", "delivered"}
Kinds == {"none", "delivered-not-done", "partial-not-started",
          "done-unresolved", "success-unevidenced",
          "delivered-then-superseded", "superseded-without-supersession"}

AllStatuses == {"Proposed", "Accepted", "Rejected", "Superseded", "Retired", "Draft",
                "Discussion", "Shipped", "Planned", "InProgress", "Done", "WontDo",
                "Open", "Fixed", "WontFix", "Not a bug", "Met", "Dropped"}

Records == AdrRecs \cup RfcRecs \cup SpecRecs \cup MileRecs \cup BugRecs \cup CondRecs
DeliveryRecs == MileRecs \cup BugRecs

TypeOf(r) == CASE r \in AdrRecs  -> "adr"
               [] r \in RfcRecs  -> "rfc"
               [] r \in SpecRecs -> "spec"
               [] r \in MileRecs -> "milestone"
               [] r \in BugRecs  -> "bug"
               [] r \in CondRecs -> "condition"

(***************************************************************************)
(* 1. Declared tables: .urzua/config.yaml, record_types.<type>.statuses,   *)
(*    authority.gates and narrative_fields. One type per line; the         *)
(*    agreement test reads these lines.                                    *)
(***************************************************************************)
Types == {"adr", "rfc", "spec", "milestone", "bug", "condition"}

Values == [
    adr       |-> {"Proposed", "Accepted", "Rejected", "Superseded", "Retired"},
    rfc       |-> {"Draft", "Discussion", "Accepted", "Rejected", "Superseded"},
    spec      |-> {"Draft", "Accepted", "Shipped"},
    milestone |-> {"Planned", "InProgress", "Done", "WontDo", "Superseded"},
    bug       |-> {"Open", "Fixed", "WontFix", "Not a bug", "Rejected"},
    condition |-> {"Open", "Met", "Dropped"}
  ]

Initial == [
    adr       |-> {"Proposed"},
    rfc       |-> {"Draft"},
    spec      |-> {"Draft"},
    milestone |-> {"Planned", "Done"},
    bug       |-> {"Open", "Fixed"},
    condition |-> {"Open"}
  ]

Success == [
    adr       |-> {"Accepted"},
    rfc       |-> {"Accepted"},
    spec      |-> {"Accepted", "Shipped"},
    milestone |-> {"Done", "Superseded"},
    bug       |-> {"Fixed"},
    condition |-> {"Met"}
  ]

Failure == [
    adr       |-> {"Rejected", "Superseded", "Retired"},
    rfc       |-> {"Rejected", "Superseded"},
    spec      |-> {},
    milestone |-> {"WontDo"},
    bug       |-> {"WontFix", "Not a bug", "Rejected"},
    condition |-> {"Dropped"}
  ]

Transitions == [
    adr       |-> {<<"Proposed", "Accepted">>, <<"Proposed", "Rejected">>, <<"Accepted", "Superseded">>, <<"Accepted", "Retired">>},
    rfc       |-> {<<"Draft", "Discussion">>, <<"Draft", "Accepted">>, <<"Draft", "Rejected">>, <<"Discussion", "Draft">>, <<"Discussion", "Accepted">>, <<"Discussion", "Rejected">>, <<"Accepted", "Superseded">>, <<"Rejected", "Draft">>},
    spec      |-> {<<"Draft", "Accepted">>, <<"Accepted", "Shipped">>},
    milestone |-> {<<"Planned", "InProgress">>, <<"Planned", "Done">>, <<"Planned", "WontDo">>, <<"InProgress", "Planned">>, <<"InProgress", "Done">>, <<"InProgress", "WontDo">>, <<"Done", "Planned">>, <<"Done", "InProgress">>, <<"Done", "Superseded">>, <<"Superseded", "InProgress">>},
    bug       |-> {<<"Open", "Fixed">>, <<"Open", "WontFix">>, <<"Open", "Not a bug">>, <<"Open", "Rejected">>, <<"Fixed", "Open">>, <<"WontFix", "Open">>, <<"Not a bug", "Open">>, <<"Rejected", "Open">>},
    condition |-> {<<"Open", "Met">>, <<"Open", "Dropped">>}
  ]

\* statuses.delivery.items.superseded.status: the status of a delivered record
\* whose every item a decision superseded.
SupersededStatus == [
    adr       |-> {},
    rfc       |-> {},
    spec      |-> {},
    milestone |-> {"Superseded"},
    bug       |-> {},
    condition |-> {}
  ]

Gated == [
    adr       |-> {},
    rfc       |-> {},
    spec      |-> {},
    milestone |-> {},
    bug       |-> {},
    condition |-> {}
  ]

\* This repository declares no type gate (ADR-89, amendment of 2026-12-11), so
\* the gate is checked against the gates a fixture declares: the engine
\* conformance fixture's authority (lifecycle_conform.rs) and the agreement test
\* compare this table to that fixture's configuration.
FixtureGated == [
    adr       |-> {"Accepted", "Rejected", "Superseded", "Retired"},
    rfc       |-> {"Accepted", "Rejected", "Superseded"},
    spec      |-> {},
    milestone |-> {},
    bug       |-> {},
    condition |-> {}
  ]

Gates == IF GateTable = "fixture" THEN FixtureGated ELSE Gated

NarrativeTypes == [
    adr       |-> {},
    rfc       |-> {},
    spec      |-> {},
    milestone |-> {"Blocked-on"},
    bug       |-> {"Blocked-on"},
    condition |-> {}
  ]

ASSUME \A h \in BlockHolders : NarrativeTypes[TypeOf(h)] /= {}

(***************************************************************************)
(* 2. Modelled checks, written from the cited specs and ADRs. A broken     *)
(*    variant changes one of these and nothing else.                       *)
(***************************************************************************)

\* Where a record may be filed. SPEC-16: "a decision is filed Proposed";
\* SPEC-17: "a proposal is filed Draft"; SPEC-18: "a spec is filed Draft";
\* SPEC-6: "filed Planned, or Done when the PR that files it delivers it";
\* SPEC-9: "filed Open, or Fixed when the PR that files it fixes it";
\* SPEC-23: "a condition is filed Open, never already Met".
FiledAt(t, s) ==
    CASE t = "adr"       -> s = "Proposed"
      [] t = "rfc"       -> s = "Draft"
      [] t = "spec"      -> s = "Draft"
      [] t = "milestone" -> s \in {"Planned", "Done"}
      [] t = "bug"       -> s \in {"Open", "Fixed"}
      [] t = "condition" -> s = "Open"

\* What status.transition-allowed admits, from each type spec's prose.
SpecAllows(t, f, s) ==
    CASE t = "adr" ->
            \* SPEC-16: "is then Accepted or Rejected, and an Accepted one is
            \* later Superseded or Retired; no move leaves Rejected,
            \* Superseded or Retired."
            \/ f = "Proposed" /\ s \in {"Accepted", "Rejected"}
            \/ f = "Accepted" /\ s \in {"Superseded", "Retired"}
                                /\ ~(Variant = "check-drops-move" /\ s = "Retired")
      [] t = "rfc" ->
            \* SPEC-17: "moves between Draft and Discussion, and is Accepted or
            \* Rejected from either; an Accepted one can be Superseded. A
            \* Rejected proposal can be reopened as a Draft."
            \/ f \in {"Draft", "Discussion"} /\ s \in {"Draft", "Discussion", "Accepted", "Rejected"}
            \/ f = "Accepted" /\ s = "Superseded"
            \/ f = "Rejected" /\ s = "Draft"
      [] t = "spec" ->
            \* SPEC-18: "becomes Accepted, then Shipped, and no move goes back
            \* or skips a step."
            \/ f = "Draft" /\ s = "Accepted"
            \/ f = "Accepted" /\ s = "Shipped"
      [] t = "milestone" ->
            \* SPEC-6: "Done can be reopened to Planned or InProgress; WontDo is
            \* terminal". It names no limit on a move out of Planned or
            \* InProgress, so the open statuses move to any other, except that
            \* Superseded "is reached only from Done ... and goes back only to
            \* InProgress".
            \/ f \in {"Planned", "InProgress"} /\ s /= "Superseded"
            \/ f = "Done" /\ s \in {"Planned", "InProgress", "Superseded"}
            \/ f = "Superseded" /\ s = "InProgress"
      [] t = "bug" ->
            \* SPEC-9: "Open moves to any of the four others; each of them can
            \* be reopened to Open and no other move is allowed."
            \/ f = "Open"
            \/ s = "Open"
      [] t = "condition" ->
            \* SPEC-23: "It moves to Met or Dropped, and both are terminal; a
            \* mistaken closure is a new condition, not a reopening."
            \/ f = "Open" /\ s \in {"Met", "Dropped"}
            \/ Variant = "check-admits-undeclared" /\ f = "Met" /\ s = "Open"

\* The statuses an authority gate covers. Under the fixture, ADR-89 (amendment
\* of 2026-11-06): "Accepted, Rejected, Superseded and Retired for ADRs and
\* Accepted, Rejected and Superseded for RFCs". This repository gates none
\* (ADR-89, amendment of 2026-12-11).
GateNames(t, s) ==
    /\ GateTable = "fixture"
    /\ \/ t = "adr" /\ s \in {"Accepted", "Rejected", "Superseded", "Retired"}
       \/ t = "rfc" /\ s \in {"Accepted", "Rejected", "Superseded"}

\* The agent gate (harness/gate.rs): ADR-89 section 4 refuses an agent's move
\* to a gated status, and its amendment of 2026-11-14 (leaving a gate)
\* refuses a move "out of a gated status" to one that gate does not name.
AgentRefused(t, f, s) ==
    LET to == IF Variant = "gate-flipped" THEN ~GateNames(t, s) ELSE GateNames(t, s)
        leaving == GateNames(t, f) /\ ~GateNames(t, s)
    IN  \/ to
        \/ leaving /\ Variant /= "gate-ignores-leaving"

\* The engine's verdict on one record. ADR-96 section 2 (milestone, items):
\* r_d >= 1 and no unresolved item is delivered, r_d >= 1 with one is partial,
\* r = 0 is unevidenced; a success with an unresolved item is a guaranteed
\* error. SPEC-6: delivered evidence "under Planned or InProgress" disagrees.
\* ADR-84 and SPEC-9 (bug, evidence field): delivered evidence under Open
\* disagrees, and a done record with no evidence is reported.
ItemCount(it, r, v) == Cardinality({i \in Items : it[r][i] = v})

Standing(it, r) ==
    LET rd == ItemCount(it, r, "delivered")
        rr == rd + ItemCount(it, r, "specified")
        un == ItemCount(it, r, "open")
    IN  CASE rd >= 1 /\ un = 0 -> "delivered"
          [] rd >= 1           -> "partial"
          [] rr >= 1           -> "specified"
          [] OTHER             -> "unevidenced"

\* SPEC-6 "A superseded milestone": "every Done-means item is waived
\* superseded-by-decision and none resolves"; one with no items is not.
EverySuperseded(it, r) ==
    IF Variant = "superseded-any-item"
    THEN ItemCount(it, r, "superseded") > 0
    ELSE Items /= {} /\ ItemCount(it, r, "superseded") = Cardinality(Items)

VerdictOf(st, it, ev, r) ==
    LET s == st[r] IN
    CASE r \in MileRecs ->
            CASE s = "Superseded" /\ ~EverySuperseded(it, r)                   -> "superseded-without-supersession"
              [] s = "Superseded"                                              -> "none"
              [] s = "Done" /\ EverySuperseded(it, r)                          -> "delivered-then-superseded"
              [] s = "Done" /\ ItemCount(it, r, "open") > 0                    -> "done-unresolved"
              [] s \in {"Planned", "InProgress"} /\ Standing(it, r) = "delivered" -> "delivered-not-done"
              [] s = "Planned" /\ Standing(it, r) = "partial"                  -> "partial-not-started"
              [] s = "Done" /\ Standing(it, r) = "unevidenced"                 -> "success-unevidenced"
              [] OTHER                                                         -> "none"
      [] r \in BugRecs ->
            CASE s = "Open" /\ ev[r] = "delivered" -> "delivered-not-done"
              [] s = "Fixed" /\ ev[r] = "none"     -> "success-unevidenced"
              [] OTHER                             -> "none"
      [] OTHER -> "none"

VerdictIn(st, r) == VerdictOf(st, items, evidence, r)

\* What fix --apply writes for one record. ADR-84 and ADR-96 section 2: the
\* delivered case is repaired to the type's set status (Done, Fixed), partial
\* work under Planned to InProgress, and "fix never downgrades a success
\* status". SPEC-6: fix "moves a Done milestone to" Superseded when a decision
\* superseded every item. ADR-89 section 4 (and the ADR-70 amendment): a status a gate names
\* is a decider's, so fix never writes it.
FixTarget(st, r) ==
    LET t == TypeOf(r)
        v == VerdictIn(st, r)
        want ==
            CASE v = "delivered-not-done" -> IF t = "milestone" THEN "Done" ELSE "Fixed"
              [] v = "partial-not-started" -> "InProgress"
              [] v = "delivered-then-superseded" /\ Variant /= "fix-skips-superseded" -> "Superseded"
              [] Variant = "fix-reopens" /\ v = "done-unresolved" ->
                    IF ItemCount(items, r, "delivered") >= 1 THEN "InProgress" ELSE "Planned"
              [] Variant = "fix-ignores-not-done" /\ r \in MileRecs
                    /\ st[r] = "WontDo" /\ Standing(items, r) = "delivered" -> "Done"
              [] OTHER -> st[r]
        stepped ==
            IF Variant = "fix-steps-once" /\ st[r] = "Planned" /\ want = "Done"
            THEN "InProgress" ELSE want
    IN  IF GateNames(t, stepped) THEN st[r] ELSE stepped

FixedStatus(st) == [r \in Records |-> FixTarget(st, r)]

\* narrative-field.stale (SPEC-2): a Blocked-on that "resolves to a target
\* whose Status has reached a terminal state". The terminal statuses as each
\* type spec names them: SPEC-16 "terminal once Accepted/Rejected/Superseded/
\* Retired"; SPEC-17 Accepted, Rejected, Superseded; SPEC-18 "Shipped is a
\* success ... like Accepted"; SPEC-6 Done, Superseded (it "counts as
\* finished") and "WontDo is terminal"; SPEC-9
\* "Fixed is the one success; WontFix, Not a bug and Rejected are the
\* failures"; SPEC-23 "Met or Dropped, and both are terminal".
Ended(t, s) ==
    LET ended ==
          CASE t = "adr"       -> {"Accepted", "Rejected", "Superseded", "Retired"}
            [] t = "rfc"       -> {"Accepted", "Rejected", "Superseded"}
            [] t = "spec"      -> {"Accepted", "Shipped"}
            [] t = "milestone" -> {"Done", "WontDo", "Superseded"}
            [] t = "bug"       -> {"Fixed", "WontFix", "Not a bug", "Rejected"}
            [] t = "condition" -> {"Met", "Dropped"}
        failed ==
          CASE t = "adr"       -> {"Rejected", "Superseded", "Retired"}
            [] t = "rfc"       -> {"Rejected", "Superseded"}
            [] t = "milestone" -> {"WontDo"}
            [] t = "bug"       -> {"WontFix", "Not a bug", "Rejected"}
            [] t = "condition" -> {"Dropped"}
            [] OTHER           -> {}
    IN  s \in (IF Variant = "stale-success-only" THEN ended \ failed ELSE ended)

StaleSet(st, bo) ==
    {h \in BlockHolders : bo[h] /= None /\ Ended(TypeOf(bo[h]), st[bo[h]])}

\* Every step recomputes what check reports from the state it leaves.
Observe ==
    /\ stale' = StaleSet(status', blockedOn')
    /\ verdict' = [r \in DeliveryRecs |-> VerdictOf(status', items', evidence', r)]

Move(r, f, s, by) == [rec |-> r, from |-> f, to |-> s, by |-> by]

(***************************************************************************)
(* Actions. An actor may attempt any move between the type's declared     *)
(* statuses (status.undeclared-value owns any other value); the guards     *)
(* are the checks.                                                         *)
(***************************************************************************)
Init ==
    /\ status = [r \in Records |-> Absent]
    /\ items = [r \in MileRecs |-> [i \in Items |-> "open"]]
    /\ evidence = [r \in BugRecs |-> "none"]
    /\ blockedOn = [h \in BlockHolders |-> None]
    /\ stale = {}
    /\ verdict = [r \in DeliveryRecs |-> "none"]
    /\ last = {}

\* A person files a record (`urzua new`, or the PR that files it).
File(r, s, by) ==
    /\ Variant /= "frozen"
    /\ status[r] = Absent
    /\ s \in Values[TypeOf(r)]
    /\ FiledAt(TypeOf(r), s)
    /\ by = Agent => ~AgentRefused(TypeOf(r), Absent, s)
    /\ status' = [status EXCEPT ![r] = s]
    /\ last' = {Move(r, Absent, s, by)}
    /\ UNCHANGED <<items, evidence, blockedOn>>
    /\ Observe

\* An agent or the maintainer edits a record's Status.
Edit(r, f, s, by) ==
    /\ Variant /= "frozen"
    /\ status[r] = f
    /\ f /= Absent
    /\ s /= f
    /\ s \in Values[TypeOf(r)]
    /\ SpecAllows(TypeOf(r), f, s)
    /\ by = Agent => ~AgentRefused(TypeOf(r), f, s)
    /\ status' = [status EXCEPT ![r] = s]
    /\ last' = {Move(r, f, s, by)}
    /\ UNCHANGED <<items, evidence, blockedOn>>
    /\ Observe

\* `urzua fix --apply` over every record; enabled when it writes something.
FixApply ==
    /\ Variant /= "frozen"
    /\ status' = FixedStatus(status)
    /\ status' /= status
    /\ last' = {Move(r, status[r], status'[r], Fix) : r \in {x \in Records : status'[x] /= status[x]}}
    /\ UNCHANGED <<items, evidence, blockedOn>>
    /\ Observe

\* A Done means item gains, loses or changes its evidence, or is waived.
SetItem(r, i, v) ==
    /\ items[r][i] /= v
    /\ items' = [items EXCEPT ![r][i] = v]
    /\ last' = {}
    /\ UNCHANGED <<status, evidence, blockedOn>>
    /\ Observe

\* A bug's Realized-by gains or loses evidence that resolves.
SetEvidence(r, v) ==
    /\ evidence[r] /= v
    /\ evidence' = [evidence EXCEPT ![r] = v]
    /\ last' = {}
    /\ UNCHANGED <<status, items, blockedOn>>
    /\ Observe

\* Blocked-on set to name a record, or cleared.
SetBlockedOn(h, x) ==
    /\ status[h] /= Absent
    /\ blockedOn[h] /= x
    /\ x /= h
    /\ blockedOn' = [blockedOn EXCEPT ![h] = x]
    /\ last' = {}
    /\ UNCHANGED <<status, items, evidence>>
    /\ Observe

\* Conformance of revision-log history only: a record observed mid-life.
Reset(r, s) ==
    /\ AnyStart
    /\ s \in Values[TypeOf(r)]
    /\ status' = [status EXCEPT ![r] = s]
    /\ \E it \in [Items -> ItemStates] :
          items' = IF r \in MileRecs THEN [items EXCEPT ![r] = it] ELSE items
    /\ \E ev \in EvidenceStates :
          evidence' = IF r \in BugRecs THEN [evidence EXCEPT ![r] = ev] ELSE evidence
    /\ last' = {}
    /\ UNCHANGED blockedOn
    /\ Observe

Next ==
    \/ \E r \in Records, s \in AllStatuses, by \in Persons : File(r, s, by)
    \/ \E r \in Records, f \in AllStatuses, s \in AllStatuses, by \in Persons :
          Edit(r, f, s, by)
    \/ FixApply
    \/ \E r \in MileRecs, i \in Items, v \in ItemStates : SetItem(r, i, v)
    \/ \E r \in BugRecs, v \in EvidenceStates : SetEvidence(r, v)
    \/ \E h \in BlockHolders, x \in Records \cup {None} : SetBlockedOn(h, x)
    \/ \E r \in Records, s \in AllStatuses : Reset(r, s)

Spec == Init /\ [][Next]_vars

(***************************************************************************)
(* 3. Invariants. Each reads the declared tables, never a modelled check.  *)
(***************************************************************************)
TypeOK ==
    /\ \A t \in Types : Values[t] \subseteq AllStatuses
    /\ \A r \in Records : status[r] \in Values[TypeOf(r)] \cup {Absent}
    /\ items \in [MileRecs -> [Items -> ItemStates]]
    /\ evidence \in [BugRecs -> EvidenceStates]
    /\ blockedOn \in [BlockHolders -> Records \cup {None}]
    /\ stale \subseteq BlockHolders

\* (a) SPEC-6, 9, 16, 17, 18, 23 and ADR-72: every move applied is one the
\* type's declared transitions list, and a record is filed at a declared
\* initial status.
AppliedMovesDeclared ==
    \A m \in last :
        IF m.from = Absent THEN m.to \in Initial[TypeOf(m.rec)]
        ELSE <<m.from, m.to>> \in Transitions[TypeOf(m.rec)]

\* (c) ADR-89 section 4: an agent, or fix --apply on an agent's behalf, never
\* moves a record to a status an authority gate names.
AgentNeverGated ==
    \A m \in last : m.by /= Maintainer => m.to \notin Gates[TypeOf(m.rec)]

\* (c) ADR-89, amendment of 2026-11-14 (leaving a gate): nor out of one.
AgentNeverLeavesGate ==
    \A m \in last : m.by /= Maintainer => m.from \notin Gates[TypeOf(m.rec)]

\* (d) ADR-84, ADR-96 section 2: fix --apply writes only a move the
\* transitions allow ...
FixWritesDeclaredMoves ==
    \A m \in last : m.by = Fix => <<m.from, m.to>> \in Transitions[TypeOf(m.rec)]

\* Every Done means item of the record is waived as superseded, and it has one.
WhollySuperseded(r) == Items /= {} /\ \A i \in Items : items[r][i] = "superseded"

\* ... never downgrades a success status (ADR-96 section 2, ADR-84). The one
\* move it makes out of a success status is to another, the declared superseded
\* status, and only on a record whose every item is superseded (SPEC-6, MILE-422)
FixNeverDowngrades ==
    \A m \in last :
        (m.by = Fix /\ m.from \in Success[TypeOf(m.rec)]) =>
            /\ m.to \in Success[TypeOf(m.rec)] \cap SupersededStatus[TypeOf(m.rec)]
            /\ m.rec \in MileRecs
            /\ WhollySuperseded(m.rec)

\* ... and a second run changes nothing (MILE-382's own requirement).
FixIdempotent ==
    FixedStatus(FixedStatus(status)) = FixedStatus(status)

\* SPEC-6 "A superseded milestone", SPEC-3 items.superseded: check reports the
\* superseded status on exactly the records some item of which is not superseded,
\* or that have none, and another success status on exactly those whose every
\* item is.
SupersessionIsReported ==
    \A r \in MileRecs :
        LET sup == SupersededStatus[TypeOf(r)]
        IN  /\ verdict[r] = "superseded-without-supersession" <=>
                  status[r] \in sup /\ ~WhollySuperseded(r)
            /\ verdict[r] = "delivered-then-superseded" <=>
                  status[r] \in Success[TypeOf(r)] \ sup /\ WhollySuperseded(r)

\* The same section: fix --apply moves the latter to the superseded status.
FixMovesToSuperseded ==
    \A r \in MileRecs :
        (status[r] \in Success[TypeOf(r)] /\ WhollySuperseded(r)) =>
            FixedStatus(status)[r] \in SupersededStatus[TypeOf(r)]

\* (e) SPEC-6, SPEC-9 (Blocked-on) and SPEC-2: a holder whose Blocked-on names
\* a record at a declared terminal (success or failure) status is exactly the
\* case narrative-field.stale reports.
StaleIsReported ==
    \A h \in BlockHolders :
        h \in stale <=>
            /\ blockedOn[h] /= None
            /\ status[blockedOn[h]] \in Success[TypeOf(blockedOn[h])] \cup Failure[TypeOf(blockedOn[h])]

\* (b) and (f): reachability witnesses. Each is checked by invariant
\* negation: everystate must report it violated (exit 12), which shows the
\* status is reached. A run that exits 0 reached nothing of the kind.
NotReached ==
    ~\E r \in Records : TypeOf(r) = WitnessType /\ status[r] = WitnessStatus

\* (f) a success status reached with no status.delivery-agreement finding.
NoCleanSuccess ==
    ~\E r \in Records :
        /\ TypeOf(r) = WitnessType
        /\ status[r] = WitnessStatus
        /\ WitnessStatus \in Success[WitnessType]
        /\ (r \in DeliveryRecs => VerdictIn(status, r) = "none")
=============================================================================
