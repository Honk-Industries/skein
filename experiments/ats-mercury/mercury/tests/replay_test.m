% Tests for SKIPC1 parsing, journal record parsing, replay validation and events.

:- module replay_test.

:- interface.

:- import_module io.

:- pred main(io::di, io::uo) is det.

:- implementation.

:- import_module bool.
:- import_module char.
:- import_module events.
:- import_module int.
:- import_module ipc.
:- import_module list.
:- import_module maybe.
:- import_module pair.
:- import_module records.
:- import_module replay.
:- import_module string.

:- pred check(string::in, bool::in, io::di, io::uo) is det.
check(Name, Cond, !IO) :-
    (if Cond = yes then
        true
     else
        io.write_string("FAIL: " ++ Name ++ "\n", !IO),
        io.set_exit_status(1, !IO)).

main(!IO) :-
    test_valid_records(!IO),
    test_missing_receipt(!IO),
    test_not_sent(!IO),
    test_duplicate_intent(!IO),
    test_receipt_without_intent(!IO),
    test_wrong_outcome(!IO),
    test_ask_rules(!IO),
    test_ask_open_and_answer(!IO),
    test_torn_and_corrupt(!IO),
    test_malformed(!IO),
    test_next_run_tools(!IO),
    test_next_reach_change(!IO),
    test_tool_and_search_and_renewal(!IO),
    test_changed_and_other_records(!IO),
    test_costs_and_duplicates(!IO),
    io.write_string("replay_test finished\n", !IO).

% ---------------------------------------------------------------------------
% JSON encoding helpers

:- func sha64 = string.
sha64 = "0000000000000000000000000000000000000000000000000000000000000000".

:- func js(string) = json.
js(S) = jstr(S).

:- func jn = json.
jn = jnull.

:- func jb(bool) = json.
jb(B) = jbool(B).

:- func ji(int) = json.
ji(N) = jnum(int_to_string(N)).

:- func ja(list(json)) = json.
ja(L) = jarr(L).

:- func jo(list(pair(string, json))) = json.
jo(F) = jobj(F).

:- func f(string, json) = pair(string, json).
f(K, V) = pair(K, V).

:- func maybe_str(maybe(string)) = json.
maybe_str(no) = jnull.
maybe_str(yes(S)) = jstr(S).

:- func hex_val(char) = int.
hex_val(C) = char.to_int(C).

:- func hex_digit_char(int) = char.
hex_digit_char(N) = char.det_from_int(Code) :-
    (if N >= 0, N =< 9 then Code = 48 + N
     else if N >= 10, N =< 15 then Code = 87 + N
     else Code = 63).

:- func hex_chars(list(char), list(char)) = list(char).
hex_chars([], Acc) = list.reverse(Acc).
hex_chars([C | Rest], Acc) = hex_chars(Rest, [Lo, Hi | Acc]) :-
    N = hex_val(C),
    Hi = hex_digit_char(N / 16),
    Lo = hex_digit_char(N mod 16).

:- func hex_encode(string) = string.
hex_encode(S) = string.from_char_list(hex_chars(string.to_char_list(S), [])).

:- func concat(list(string)) = string.
concat([]) = "".
concat([S | Rest]) = S ++ concat(Rest).

:- func enc_fields(list(pair(string, json))) = string.
enc_fields([]) = "".
enc_fields([K - V | Rest]) = enc(jstr(K)) ++ enc(V) ++ enc_fields(Rest).

:- func enc(json) = string.
enc(jnull) = "n".
enc(jbool(yes)) = "t".
enc(jbool(no)) = "f".
enc(jnum(Raw)) = "d" ++ int_to_string(string.length(Raw)) ++ ":" ++ Raw.
enc(jstr(S)) = "s" ++ int_to_string(string.length(S)) ++ ":" ++ hex_encode(S).
enc(jarr(Items)) = "a" ++ concat(map_enc(Items)) ++ "e".
enc(jobj(Fields)) = "o" ++ enc_fields(Fields) ++ "e".

:- func map_enc(list(json)) = list(string).
map_enc([]) = [].
map_enc([V | Rest]) = [enc(V) | map_enc(Rest)].

:- func map_js(list(string)) = list(json).
map_js([]) = [].
map_js([S | Rest]) = [jstr(S) | map_js(Rest)].

:- func frames_lines(list(json), int) = string.
frames_lines([], _) = "".
frames_lines([V | Rest], N) =
    "F " ++ int_to_string(N) ++ " - " ++ sha64 ++ " " ++ enc(V) ++ "\n" ++
    frames_lines(Rest, N + 1).

:- func stream(list(json), string) = string.
stream(Frames, TailLine) =
    "SKIPC1\n" ++ frames_lines(Frames, 1) ++ TailLine ++ "\nZ\n".

:- func clean_stream(list(json)) = string.
clean_stream(Frames) = stream(Frames, "T clean 0 ").

% ---------------------------------------------------------------------------
% Record constructors

:- func open_json(string) = json.
open_json(Thread) = jo([
    f("kind", js("open")),
    f("thread", js(Thread)),
    f("renderer", ji(1)),
    f("unix_ms", ji(0))
]).

:- func route_json = json.
route_json = jo([
    f("name", js("r")),
    f("base_url", js("https://example.test/v1")),
    f("model", js("m")),
    f("billing", js("metered"))
]).

:- func terms_json(list(string), list(string)) = json.
terms_json(Reads, Writes) = jo([
    f("kind", js("terms")),
    f("folder", js("/tmp")),
    f("reads", ja(map_js(Reads))),
    f("writes", ja(map_js(Writes))),
    f("route", route_json)
]).

:- func terms_full_json = json.
terms_full_json = jo([
    f("kind", js("terms")),
    f("folder", js("/tmp")),
    f("system", js("sys")),
    f("tool_guidance", js("guide")),
    f("reads", ja([js("/tmp")])),
    f("writes", ja([])),
    f("web", jb(yes)),
    f("search", jo([
        f("name", js("s")),
        f("service", js("parallel")),
        f("url", js("https://api.parallel.ai/v1")),
        f("mode", js("fast")),
        f("credential_file", js("/key")),
        f("price_usd", js("0.005")),
        f("checked_on", js("2026-12-28"))
    ])),
    f("delegation", js("balanced")),
    f("delegation_pinned", jb(yes)),
    f("mcp", ja([js("m")])),
    f("tools", ja([js("t")])),
    f("origin", jo([f("from", js("project")), f("like", js("look"))])),
    f("view_notice", js("notice")),
    f("route", jo([
        f("name", js("r")),
        f("base_url", js("https://api.anthropic.com")),
        f("model", js("m")),
        f("billing", js("subscription")),
        f("providers", ja([js("p")])),
        f("effort", js("high")),
        f("effort_pinned", jb(yes)),
        f("tier", js("priority")),
        f("key_file", js("/k")),
        f("only_from", js("o")),
        f("only_as", js("a")),
        f("settings", jo([f("stream", jb(yes))]))
    ]))
]).

:- func say_json(string) = json.
say_json(Text) = jo([
    f("kind", js("say")),
    f("text", js(Text))
]).

:- func model_params(string) = json.
model_params(Model) = jo([f("model", js(Model))]).

:- func model_request_effect(string, string, json) = json.
model_request_effect(Api, Billing, Params) = jo([
    f("effect", js("model")),
    f("api", js(Api)),
    f("base_url", js("https://example.test/v1")),
    f("billing", js(Billing)),
    f("system", jn),
    f("params", Params),
    f("request_sha256", js("abc")),
    f("reserved", ji(0))
]).

:- func intent_model_json(string, string, string, json) = json.
intent_model_json(Id, Api, Billing, Params) = jo([
    f("kind", js("intent")),
    f("id", js(Id)),
    f("effect", model_request_effect(Api, Billing, Params))
]).

:- func billing_settled(int) = json.
billing_settled(Picos) = jo([
    f("status", js("settled")),
    f("cost_picos", ji(Picos))
]).

:- func billing_zero = json.
billing_zero = jo([
    f("status", js("verified_zero")),
    f("reason", js("local"))
]).

:- func billing_not_metered = json.
billing_not_metered = jo([f("status", js("not_metered"))]).

:- func tool_call_json(string, string, string) = json.
tool_call_json(Id, Name, Args) = jo([
    f("id", js(Id)),
    f("type", js("function")),
    f("function", jo([f("name", js(Name)), f("arguments", js(Args))]))
]).

:- func model_outcome(string, json, list(json), maybe(string)) = json.
model_outcome(Status, Billing, Calls, Error) = jo([
    f("outcome", js("model")),
    f("status", js(Status)),
    f("billing", Billing),
    f("text", js("hi")),
    f("tool_calls", ja(Calls)),
    f("raw", js("")),
    f("error", maybe_str(Error))
]).

:- func receipt_model_json(string, int, json) = json.
receipt_model_json(Id, Ms, Outcome) = jo([
    f("kind", js("receipt")),
    f("id", js(Id)),
    f("duration_ms", ji(Ms)),
    f("outcome", Outcome)
]).

:- func effect_tool_json(string, string, string) = json.
effect_tool_json(CallId, Name, Args) = jo([
    f("effect", js("tool")),
    f("id", js(CallId)),
    f("type", js("function")),
    f("function", jo([f("name", js(Name)), f("arguments", js(Args))]))
]).

:- func intent_tool_json(string, string, string, string) = json.
intent_tool_json(RecId, CallId, Name, Args) = jo([
    f("kind", js("intent")),
    f("id", js(RecId)),
    f("effect", effect_tool_json(CallId, Name, Args))
]).

:- func tool_outcome(bool, string) = json.
tool_outcome(Ran, Content) = jo([
    f("outcome", js("tool")),
    f("ran", jb(Ran)),
    f("error", jn),
    f("content", js(Content))
]).

:- func receipt_tool_json(string, int, bool, string) = json.
receipt_tool_json(Id, Ms, Ran, Content) = jo([
    f("kind", js("receipt")),
    f("id", js(Id)),
    f("duration_ms", ji(Ms)),
    f("outcome", tool_outcome(Ran, Content))
]).

:- func search_effect_json(string, string) = json.
search_effect_json(By, PriceUsd) = jo([
    f("effect", js("search")),
    f("by", js(By)),
    f("url", js("https://search.test")),
    f("body", jo([f("q", js("x"))])),
    f("price_usd", js(PriceUsd))
]).

:- func intent_search_json(string, string, string) = json.
intent_search_json(RecId, By, PriceUsd) = jo([
    f("kind", js("intent")),
    f("id", js(RecId)),
    f("effect", search_effect_json(By, PriceUsd))
]).

:- func receipt_search_json(string, bool) = json.
receipt_search_json(Id, Sent) = jo([
    f("kind", js("receipt")),
    f("id", js(Id)),
    f("duration_ms", ji(1)),
    f("outcome", jo([f("outcome", js("search")), f("sent", jb(Sent))]))
]).

:- func renewal_effect_json(string) = json.
renewal_effect_json(Url) = jo([f("effect", js("renewal")), f("url", js(Url))]).

:- func intent_renewal_json(string, string) = json.
intent_renewal_json(RecId, Url) = jo([
    f("kind", js("intent")),
    f("id", js(RecId)),
    f("effect", renewal_effect_json(Url))
]).

:- func receipt_renewal_json(string, bool, maybe(string)) = json.
receipt_renewal_json(Id, Sent, Error) = jo([
    f("kind", js("receipt")),
    f("id", js(Id)),
    f("duration_ms", ji(1)),
    f("outcome", jo([
        f("outcome", js("renewal")),
        f("sent", jb(Sent)),
        f("error", maybe_str(Error))
    ]))
]).

:- func pairs_json(list(pair(string, string))) = json.
pairs_json([]) = ja([]).
pairs_json([A - B | Rest]) = ja([ja([js(A), js(B)]) | pair_items(Rest)]).

:- func pair_items(list(pair(string, string))) = list(json).
pair_items([]) = [].
pair_items([A - B | Rest]) = [ja([js(A), js(B)]) | pair_items(Rest)].

:- func ask_json(string, string, string, list(pair(string, string))) = json.
ask_json(Id, Kind, Title, Choices) = jo([
    f("kind", js("ask")),
    f("id", js(Id)),
    f("ask_kind", js(Kind)),
    f("title", js(Title)),
    f("facts", ja([])),
    f("choices", pairs_json(Choices)),
    f("waits", js("waiting"))
]).

:- func answer_json(string, maybe(int), string) = json.
answer_json(Id, Choice, Text) = jo(Fields) :-
    ChoiceFields = (if Choice = yes(N) then [f("choice", ji(N))] else []),
    Fields = [f("kind", js("answer")), f("id", js(Id))] ++ ChoiceFields ++
        [f("text", js(Text))].

:- func withdraw_json(string, string) = json.
withdraw_json(Id, Why) = jo([
    f("kind", js("withdraw")),
    f("id", js(Id)),
    f("why", js(Why))
]).

% ---------------------------------------------------------------------------
% Stream loading and event helpers

:- type frames_load
    --->    fl_ok(list(replay_frame))
    ;       fl_bad(string).

:- type test_load
    --->    tl_ok(replay_state, replay_tail)
    ;       tl_bad(string).

:- func to_frames(list(ipc_frame)) = frames_load.
to_frames([]) = fl_ok([]).
to_frames([IpcFrame | Rest]) = Res :-
    IpcFrame = ipc_frame(Seq, At, Sha, Value),
    ( parse_record(Value) = record_ok(Record) ->
        ( to_frames(Rest) = fl_ok(Tail) ->
            Res = fl_ok([replay_frame(Seq, At, Sha, Record) | Tail])
        ; to_frames(Rest) = fl_bad(Msg) ->
            Res = fl_bad(Msg)
        ; Res = fl_bad("frame failed"))
    ; parse_record(Value) = record_error(E) ->
        Res = fl_bad(record_error_message(E))
    ; Res = fl_bad("record failed")).

:- func tail_of(maybe(ipc_tail_info), maybe(string)) = replay_tail.
tail_of(_, yes(Detail)) = replay_stream_error(Detail).
tail_of(no, no) = replay_stream_error("missing tail").
tail_of(yes(Info), no) = Tail :-
    Info = ipc_tail_info(State, Offset, Detail),
    (if State = tail_clean then Tail = replay_clean
     else if State = tail_torn then Tail = replay_torn(Offset, Detail)
     else Tail = replay_corrupt(Offset, Detail)).

:- func load_stream(string) = test_load.
load_stream(S) = Load :-
    (if parse_ipc(S) = ipc_ok(Stream) then
        Stream = ipc_stream(IpcFrames, TailOpt, Failure),
        ( to_frames(IpcFrames) = fl_ok(Frames) ->
            Tail = tail_of(TailOpt, Failure),
            ( replay_frames(Frames, Tail) = replay_ok(State, TailOut) ->
                Load = tl_ok(State, TailOut)
             ; replay_frames(Frames, Tail) = replay_bad(E) ->
                Load = tl_bad(replay_error_message(E))
             ; Load = tl_bad("replay failed"))
         ; to_frames(IpcFrames) = fl_bad(Msg) ->
            Load = tl_bad(Msg)
         ; Load = tl_bad("frame conversion failed"))
     else if parse_ipc(S) = ipc_bad(E) then
        Load = tl_bad(ipc_error_message(E))
     else
        Load = tl_bad("parse failed")).

:- func json_get(json, string) = maybe(json).
json_get(Value, Key) = Res :-
    (if Value = jobj(Fields) then Res = obj_lookup(Fields, Key) else Res = no).

:- func find_event(string, list(json)) = maybe(json).
find_event(_, []) = no.
find_event(Name, [Event | Rest]) = Res :-
    (if json_get(Event, "event") = yes(jstr(Found)), Found = Name then
        Res = yes(Event)
     else
        Res = find_event(Name, Rest)).

:- func has_event(string, list(json)) = bool.
has_event(Name, Events) = Res :-
    (if find_event(Name, Events) = yes(_) then Res = yes else Res = no).

:- func event_field(string, string, list(json)) = maybe(json).
event_field(Name, Field, Events) = Res :-
    (if find_event(Name, Events) = yes(Event), json_get(Event, Field) = yes(V) then
        Res = yes(V)
     else
        Res = no).

:- func has_sub(string, string) = bool.
has_sub(Haystack, Needle) = Res :-
    (if string.sub_string_search(Haystack, Needle, _) then Res = yes else Res = no).

:- func replay_ok_events(test_load) = list(json).
replay_ok_events(Load) = Events :-
    (if Load = tl_ok(State, _) then Events = events_for_state(State) else Events = []).

% ---------------------------------------------------------------------------
% Tests

:- pred test_valid_records(io::di, io::uo) is det.
test_valid_records(!IO) :-
    Frames = [
        open_json(""),
        terms_full_json,
        say_json("hello"),
        intent_model_json("m1", "chat", "metered", model_params("m")),
        receipt_model_json("m1", 5, model_outcome("completed", billing_settled(123), [], no))
    ],
    Stream = clean_stream(Frames),
    Load = load_stream(Stream),
    check("valid replay succeeds", (if Load = tl_ok(_, _) then yes else no), !IO),
    ( Load = tl_ok(State, Tail) ->
        check("valid thread id empty", (if thread_id(State) = "" then yes else no), !IO),
        check("valid tail clean", (if Tail = replay_clean then yes else no), !IO),
        check("valid terms present", (if thread_terms(State) = yes(_) then yes else no), !IO),
        check("valid no open effects", (if open_effects(State) = [] then yes else no), !IO),
        check("valid next wait", (if next_step(State) = next_wait then yes else no), !IO),
        check("valid turn starts", (if turn_starts(State) = [2] then yes else no), !IO),
        check("valid turn counts", (if current_turn_counts(State) = 1 - 0 then yes else no), !IO),
        check("valid not awaiting reply", (if awaits_reply(State) = no then yes else no), !IO),
        Events = events_for_state(State),
        check("valid began event", has_event("began", Events), !IO),
        check("valid terms event", has_event("terms", Events), !IO),
        check("valid said event", has_event("said", Events), !IO),
        check("valid request event", has_event("request", Events), !IO),
        check("valid reply event", has_event("reply", Events), !IO),
        check("valid finished event", has_event("finished", Events), !IO),
        check("valid terms search recipient",
            (if event_field("terms", "search", Events) = yes(jstr("Parallel (api.parallel.ai, fast)")) then yes else no), !IO),
        check("valid terms brief",
            (if event_field("terms", "brief", Events) = yes(jstr("m · effort high, pinned · priority tier · your Claude plan")) then yes else no), !IO),
        check("valid reply cost",
            (if event_field("reply", "cost", Events) = yes(jobj(CostFields)),
                 obj_lookup(CostFields, "picos") = yes(jnum("123")) then yes else no), !IO)
     ; true).

:- pred test_missing_receipt(io::di, io::uo) is det.
test_missing_receipt(!IO) :-
    Frames = [
        open_json(""),
        say_json("hello"),
        intent_model_json("m1", "chat", "metered", model_params("m"))
    ],
    Load = load_stream(clean_stream(Frames)),
    ( Load = tl_ok(State, _) ->
        check("missing receipt open effect",
            (if open_effects(State) = ["m1"] then yes else no), !IO),
        check("missing receipt awaits reply",
            (if awaits_reply(State) = yes then yes else no), !IO),
        check("missing receipt last call unanswered",
            (if last_call_unanswered(State) = yes then yes else no), !IO),
        Events = events_for_state(State),
        check("missing receipt lost event", has_event("lost", Events), !IO),
        check("missing receipt lost unknown cost",
            (if event_field("lost", "cost", Events) = yes(jobj(CF)),
                 obj_lookup(CF, "kind") = yes(jstr("unknown")) then yes else no), !IO),
        check("missing receipt stopped event", has_event("stopped", Events), !IO)
     ; check("missing receipt replay", no, !IO)).

:- pred test_not_sent(io::di, io::uo) is det.
test_not_sent(!IO) :-
    Frames = [
        open_json(""),
        say_json("hello"),
        intent_model_json("m1", "chat", "metered", model_params("m")),
        receipt_model_json("m1", 1,
            model_outcome("not_sent", billing_zero, [], yes("stopped_by_owner: stopped")))
    ],
    Load = load_stream(clean_stream(Frames)),
    ( Load = tl_ok(State, _) ->
        check("not_sent excluded from turn requests",
            (if current_turn_counts(State) = 0 - 0 then yes else no), !IO),
        check("not_sent last call answered",
            (if last_call_unanswered(State) = no then yes else no), !IO),
        Events = events_for_state(State),
        check("not_sent has no reply", (if has_event("reply", Events) = no then yes else no), !IO),
        check("not_sent failed has id",
            (if event_field("failed", "id", Events) = yes(jstr("m1")) then yes else no), !IO),
        check("not_sent failed has not_sent",
            (if event_field("failed", "not_sent", Events) = yes(jbool(yes)) then yes else no), !IO),
        check("not_sent failed stopped",
            (if event_field("failed", "stopped", Events) = yes(jbool(yes)) then yes else no), !IO)
     ; check("not_sent replay", no, !IO)).

:- pred test_duplicate_intent(io::di, io::uo) is det.
test_duplicate_intent(!IO) :-
    Frames = [
        open_json(""),
        intent_model_json("m1", "chat", "metered", model_params("m")),
        intent_model_json("m1", "chat", "metered", model_params("m"))
    ],
    Load = load_stream(clean_stream(Frames)),
    ( Load = tl_bad(Msg) ->
        check("duplicate intent rejected", has_sub(Msg, "duplicate effect id"), !IO)
     ; check("duplicate intent rejected", no, !IO)).

:- pred test_receipt_without_intent(io::di, io::uo) is det.
test_receipt_without_intent(!IO) :-
    Frames = [
        open_json(""),
        receipt_model_json("missing", 1, model_outcome("completed", billing_zero, [], no))
    ],
    Load = load_stream(clean_stream(Frames)),
    ( Load = tl_bad(Msg) ->
        check("receipt without intent rejected", has_sub(Msg, "receipt without a matching"), !IO)
     ; check("receipt without intent rejected", no, !IO)).

:- pred test_wrong_outcome(io::di, io::uo) is det.
test_wrong_outcome(!IO) :-
    Frames = [
        open_json(""),
        intent_model_json("m1", "chat", "metered", model_params("m")),
        receipt_tool_json("m1", 1, yes, "{}")
    ],
    Load = load_stream(clean_stream(Frames)),
    ( Load = tl_bad(Msg) ->
        check("wrong outcome type rejected", has_sub(Msg, "receipt without a matching"), !IO)
     ; check("wrong outcome type rejected", no, !IO)).

:- pred test_ask_rules(io::di, io::uo) is det.
test_ask_rules(!IO) :-
    % Permission without choices.
    S1 = clean_stream([open_json(""), ask_json("q", "permission", "Allow?", [])]),
    check("permission requires choices",
        (if load_stream(S1) = tl_bad(Msg1), has_sub(Msg1, "explicit numbered choices") = yes then yes else no), !IO),
    % Permission free-text answer.
    S2 = clean_stream([
        open_json(""),
        ask_json("q", "permission", "Allow?", ["Yes" - "allow"]),
        answer_json("q", no, "yes please")
    ]),
    check("permission requires numbered choice",
        (if load_stream(S2) = tl_bad(Msg2), has_sub(Msg2, "permission_requires_choice") = yes then yes else no), !IO),
    % Out of bounds choice.
    S3 = clean_stream([
        open_json(""),
        ask_json("q", "choice", "Pick", ["A" - "a"]),
        answer_json("q", yes(2), "A")
    ]),
    check("choice bounds checked",
        (if load_stream(S3) = tl_bad(Msg3), has_sub(Msg3, "invalid_choice") = yes then yes else no), !IO),
    % Empty free-text answer for choice.
    S4 = clean_stream([
        open_json(""),
        ask_json("q", "choice", "Pick", []),
        answer_json("q", no, "  ")
    ]),
    check("empty answer rejected",
        (if load_stream(S4) = tl_bad(Msg4), has_sub(Msg4, "empty_answer") = yes then yes else no), !IO),
    % Duplicate question id.
    S5 = clean_stream([
        open_json(""),
        ask_json("q", "choice", "Pick", []),
        answer_json("q", no, "ok"),
        ask_json("q", "choice", "Again", [])
    ]),
    check("duplicate question id rejected",
        (if load_stream(S5) = tl_bad(Msg5), has_sub(Msg5, "duplicate question id") = yes then yes else no), !IO),
    % Second active question.
    S6 = clean_stream([
        open_json(""),
        ask_json("q1", "choice", "One", []),
        ask_json("q2", "choice", "Two", [])
    ]),
    check("second active question rejected",
        (if load_stream(S6) = tl_bad(Msg6), has_sub(Msg6, "second question") = yes then yes else no), !IO),
    % Stale answer.
    S7 = clean_stream([
        open_json(""),
        ask_json("q", "choice", "Pick", []),
        answer_json("other", no, "x")
    ]),
    check("stale answer rejected",
        (if load_stream(S7) = tl_bad(Msg7), has_sub(Msg7, "stale_question") = yes then yes else no), !IO),
    % Empty id/title.
    S8 = clean_stream([open_json(""), ask_json(" ", "choice", "Pick", [])]),
    check("empty question id rejected",
        (if load_stream(S8) = tl_bad(Msg8), has_sub(Msg8, "question id") = yes then yes else no), !IO),
    S9 = clean_stream([open_json(""), ask_json("q", "choice", " ", [])]),
    check("empty question title rejected",
        (if load_stream(S9) = tl_bad(Msg9), has_sub(Msg9, "question title") = yes then yes else no), !IO),
    % Withdraw wrong id and valid withdraw.
    S10 = clean_stream([
        open_json(""),
        ask_json("q", "choice", "Pick", []),
        withdraw_json("other", "no")
    ]),
    check("withdraw wrong id rejected",
        (if load_stream(S10) = tl_bad(Msg10), has_sub(Msg10, "stale_question") = yes then yes else no), !IO),
    S11 = clean_stream([
        open_json(""),
        ask_json("q", "choice", "Pick", []),
        withdraw_json("q", "stopped")
    ]),
    check("withdraw valid succeeds", (if load_stream(S11) = tl_ok(_, _) then yes else no), !IO).

:- pred test_ask_open_and_answer(io::di, io::uo) is det.
test_ask_open_and_answer(!IO) :-
    S1 = clean_stream([
        open_json(""),
        ask_json("q", "permission", "Allow?", ["Yes" - "allow", "No" - "deny"])
    ]),
    ( load_stream(S1) = tl_ok(State1, _) ->
        check("open ask next wait_answer",
            (if next_step(State1) = next_wait_answer then yes else no), !IO),
        check("open ask state",
            (if state_open_ask(State1) = yes(open_ask("q", ask_permission, "Allow?", _, _, _, _)) then yes else no), !IO),
        Events1 = events_for_state(State1),
        check("open ask ask event", has_event("ask", Events1), !IO),
        check("open ask rest no stopped", (if has_event("stopped", Events1) = no then yes else no), !IO)
     ; check("open ask replay", no, !IO)),
    S2 = clean_stream([
        open_json(""),
        ask_json("q", "permission", "Allow?", ["Yes" - "allow", "No" - "deny"]),
        answer_json("q", yes(0), "Yes")
    ]),
    ( load_stream(S2) = tl_ok(State2, _) ->
        check("answer closes open ask",
            (if state_open_ask(State2) = no then yes else no), !IO),
        check("answer seen ask", (if has_ask(State2, "q") = yes then yes else no), !IO),
        Events2 = events_for_state(State2),
        check("answered choice is 1-based",
            (if event_field("answered", "choice", Events2) = yes(jnum("1")) then yes else no), !IO)
     ; check("answer replay", no, !IO)).

:- pred test_torn_and_corrupt(io::di, io::uo) is det.
test_torn_and_corrupt(!IO) :-
    TornStream = stream([open_json("")], "T torn 12 696e636f6d706c657465"),
    ( load_stream(TornStream) = tl_ok(_, Tail) ->
        check("torn tail replay succeeds", yes, !IO),
        check("torn tail state",
            (if Tail = replay_torn(12, "incomplete") then yes else no), !IO)
     ; check("torn tail replay", no, !IO)),
    CorruptStream = stream([open_json("")], "T corrupt 0 626164"),
    check("corrupt tail rejected",
        (if load_stream(CorruptStream) = tl_bad(Msg1), has_sub(Msg1, "tail is corrupt") = yes then yes else no), !IO),
    ErrorStream = "SKIPC1\nX 636f7272757074\n",
    check("X stream rejected",
        (if load_stream(ErrorStream) = tl_bad(Msg2), has_sub(Msg2, "corrupt") = yes then yes else no), !IO),
    check("parse X stream typed",
        (if parse_ipc(ErrorStream) = ipc_ok(ipc_stream(_, _, yes("corrupt"))) then yes else no), !IO).

:- pred test_malformed(io::di, io::uo) is det.
test_malformed(!IO) :-
    check("missing magic",
        (if parse_ipc("") = ipc_bad(ipc_missing_magic) then yes else no), !IO),
    check("bad magic",
        (if parse_ipc("F 1 - " ++ sha64 ++ " n\n") = ipc_bad(ipc_bad_magic(1, _)) then yes else no), !IO),
    check("missing end",
        (if parse_ipc("SKIPC1\n") = ipc_bad(ipc_missing_end) then yes else no), !IO),
    check("missing tail before Z",
        (if parse_ipc("SKIPC1\nZ\n") = ipc_bad(ipc_missing_tail) then yes else no), !IO),
    BadHexStream = "SKIPC1\nF 1 - " ++ sha64 ++ " s1:zz\nT clean 0 \nZ\n",
    check("malformed hex typed",
        (if parse_ipc(BadHexStream) = ipc_bad(ipc_bad_hex(2, _)) then yes else no), !IO),
    BadValueStream = "SKIPC1\nF 1 - " ++ sha64 ++ " d2:1x\nT clean 0 \nZ\n",
    check("malformed number typed",
        (if parse_ipc(BadValueStream) = ipc_bad(ipc_bad_decimal(2, _)) then yes else no), !IO),
    BadShaStream = "SKIPC1\nF 1 - abc n\nT clean 0 \nZ\n",
    check("malformed frame hash",
        (if parse_ipc(BadShaStream) = ipc_bad(ipc_bad_hex(2, _)) then yes else no), !IO),
    BadFieldStream = clean_stream([jo([f("kind", js("say"))])]),
    check("malformed required record field",
        (if load_stream(BadFieldStream) = tl_bad(Msg1), has_sub(Msg1, "say") = yes then yes else no), !IO),
    UnknownKindStream = clean_stream([jo([f("kind", js("mystery"))])]),
    check("unknown record kind rejected",
        (if load_stream(UnknownKindStream) = tl_bad(Msg2), has_sub(Msg2, "unknown record kind") = yes then yes else no), !IO),
    NotOpenStream = clean_stream([say_json("hello")]),
    check("journal must start with open",
        (if load_stream(NotOpenStream) = tl_bad(Msg3), has_sub(Msg3, "does not start with open") = yes then yes else no), !IO),
    SecondOpenStream = clean_stream([open_json(""), open_json("")]),
    check("second open rejected",
        (if load_stream(SecondOpenStream) = tl_bad(Msg4), has_sub(Msg4, "second open") = yes then yes else no), !IO),
    BadThreadIdStream = clean_stream([open_json("XYZ")]),
    check("malformed thread id rejected",
        (if load_stream(BadThreadIdStream) = tl_bad(Msg5), has_sub(Msg5, "malformed thread id") = yes then yes else no), !IO),
    BadRendererStream = clean_stream([jo([
        f("kind", js("open")),
        f("thread", js("")),
        f("renderer", ji(2)),
        f("unix_ms", ji(0))
    ])]),
    check("unsupported renderer rejected",
        (if load_stream(BadRendererStream) = tl_bad(Msg6), has_sub(Msg6, "unsupported renderer") = yes then yes else no), !IO),
    ValidThreadIdStream = clean_stream([open_json("0123456789abcdef0123456789abcdef")]),
    check("32 lowercase hex thread id accepted",
        (if load_stream(ValidThreadIdStream) = tl_ok(_, _) then yes else no), !IO),
    UpperThreadIdStream = clean_stream([open_json("0123456789ABCDEF0123456789abcdef")]),
    check("uppercase thread id rejected",
        (if load_stream(UpperThreadIdStream) = tl_bad(_) then yes else no), !IO),
    UnknownFieldStream = clean_stream([jo([
        f("kind", js("open")),
        f("thread", js("")),
        f("renderer", ji(1)),
        f("unix_ms", ji(0)),
        f("extra", js("ignored"))
    ])]),
    check("unknown additional field ignored",
        (if load_stream(UnknownFieldStream) = tl_ok(_, _) then yes else no), !IO).

:- pred test_next_run_tools(io::di, io::uo) is det.
test_next_run_tools(!IO) :-
    Calls = [tool_call_json("c1", "exec", "{\"command\":\"ls\"}"),
             tool_call_json("c2", "read", "{\"path\":\"a\"}")],
    Frames = [
        open_json(""),
        terms_json([], []),
        say_json("do it"),
        intent_model_json("m1", "chat", "metered", model_params("m")),
        receipt_model_json("m1", 2, model_outcome("completed", billing_zero, Calls, no))
    ],
    Load = load_stream(clean_stream(Frames)),
    ( Load = tl_ok(State, _) ->
        check("run tools pending both",
            (if next_step(State) = next_run_tools([tool_call("c1", "function", _), tool_call("c2", "function", _)]) then yes else no), !IO)
     ; check("run tools replay", no, !IO)),
    Frames2 = Frames ++ [intent_tool_json("t1", "c1", "exec", "{\"command\":\"ls\"}")],
    ( load_stream(clean_stream(Frames2)) = tl_ok(State2, _) ->
        check("run tools pending remaining",
            (if next_step(State2) = next_run_tools([tool_call("c2", "function", _)]) then yes else no), !IO)
     ; check("run tools after intent replay", no, !IO)).

:- pred test_next_reach_change(io::di, io::uo) is det.
test_next_reach_change(!IO) :-
    Calls = [tool_call_json("c1", "exec", "{\"command\":\"ls\"}")],
    Frames = [
        open_json(""),
        terms_json([], []),
        say_json("do it"),
        intent_model_json("m1", "chat", "metered", model_params("m")),
        receipt_model_json("m1", 2, model_outcome("completed", billing_zero, Calls, no)),
        terms_json([], ["/tmp"])
    ],
    Load = load_stream(clean_stream(Frames)),
    ( Load = tl_ok(State, _) ->
        check("terms reach change calls model",
            (if next_step(State) = next_call_model then yes else no), !IO)
     ; check("reach change replay", no, !IO)).

:- pred test_tool_and_search_and_renewal(io::di, io::uo) is det.
test_tool_and_search_and_renewal(!IO) :-
    ToolContent = "{\"exit_code\":0,\"output\":\"hi\"}",
    Frames = [
        open_json(""),
        intent_tool_json("t1", "c1", "exec", "{\"command\":\"ls\"}"),
        receipt_tool_json("t1", 3, yes, ToolContent),
        intent_search_json("s1", "parallel", "0.005"),
        receipt_search_json("s1", yes),
        intent_renewal_json("r1", "https://auth.test"),
        receipt_renewal_json("r1", yes, no)
    ],
    Load = load_stream(clean_stream(Frames)),
    ( Load = tl_ok(State, _) ->
        Events = events_for_state(State),
        check("tool event", has_event("tool", Events), !IO),
        check("tool argument",
            (if event_field("tool", "argument", Events) = yes(jstr("ls")) then yes else no), !IO),
        check("tool_end event", has_event("tool_end", Events), !IO),
        check("tool_end output",
            (if event_field("tool_end", "output", Events) = yes(jstr("hi")) then yes else no), !IO),
        check("tool_end exit_code",
            (if event_field("tool_end", "exit_code", Events) = yes(jnum("0")) then yes else no), !IO),
        check("search event", has_event("search", Events), !IO),
        check("search price",
            (if event_field("search", "price", Events) = yes(jnum("5000000000")) then yes else no), !IO),
        check("renewed event", has_event("renewed", Events), !IO),
        check("all effects closed", (if open_effects(State) = [] then yes else no), !IO)
     ; check("tool/search/renewal replay", no, !IO)).

:- pred test_changed_and_other_records(io::di, io::uo) is det.
test_changed_and_other_records(!IO) :-
    Change = jo([
        f("path", js("/tmp/a")),
        f("before", jn),
        f("after", jo([f("len", ji(3)), f("mode", ji(420))])),
        f("added", ji(1)),
        f("removed", ji(0)),
        f("patch", js("+a\n"))
    ]),
    Frames = [
        open_json(""),
        jo([f("kind", js("not_copied")), f("files", ji(1)), f("bytes", ji(10))]),
        jo([f("kind", js("changed")), f("id", js("c1")), f("files", ja([Change]))]),
        jo([f("kind", js("page")), f("id", js("c1")), f("number", ji(1)),
            f("way", ja([])), f("read_at", ji(1)), f("sha256", js("abc")),
            f("bytes", ji(1)), f("text", js("body"))]),
        jo([f("kind", js("search")), f("id", js("c1")), f("number", ji(1)),
            f("by", js("parallel")), f("queries", ja([js("q")])),
            f("asked_at", ji(1)), f("pages", ji(1)), f("text", js("res"))]),
        jo([f("kind", js("undone")), f("files", ja([js("/tmp/a")])),
            f("asked", js("do it")), f("commands", ja([js("c1")]))]),
        jo([f("kind", js("shortened")), f("kept", jo([f("after", ji(2)), f("tokens", ji(100))]))]),
        jo([f("kind", js("end")), f("why", js("limit")), f("detail", js("timed_out: slow"))])
    ],
    Load = load_stream(clean_stream(Frames)),
    ( Load = tl_ok(State, _) ->
        Events = events_for_state(State),
        check("not_copied event", has_event("not_copied", Events), !IO),
        check("changed event", has_event("changed", Events), !IO),
        check("changed file how new",
            (if event_field("changed", "files", Events) = yes(jarr([jobj(FF)])),
                 obj_lookup(FF, "how") = yes(jstr("new")) then yes else no), !IO),
        check("undone event", has_event("undone", Events), !IO),
        check("shortened event", has_event("shortened", Events), !IO),
        check("shortened kept tokens",
            (if event_field("shortened", "kept_tokens", Events) = yes(jnum("100")) then yes else no), !IO),
        check("stopped event", has_event("stopped", Events), !IO),
        check("stopped why plain",
            (if event_field("stopped", "why", Events) = yes(jstr("slow")) then yes else no), !IO),
        check("stopped reason limit",
            (if event_field("stopped", "reason", Events) = yes(jstr("limit")) then yes else no), !IO)
     ; check("other records replay", no, !IO)).


:- pred test_costs_and_duplicates(io::di, io::uo) is det.
test_costs_and_duplicates(!IO) :-
    % Verified zero and not metered are distinct from unknown.
    FramesZero = [
        open_json(""),
        say_json("hello"),
        intent_model_json("m1", "chat", "local", model_params("m")),
        receipt_model_json("m1", 1, model_outcome("completed", billing_zero, [], no))
    ],
    ( load_stream(clean_stream(FramesZero)) = tl_ok(StateZ, _) ->
        EventsZ = events_for_state(StateZ),
        check("verified_zero cost is zero",
            (if event_field("reply", "cost", EventsZ) = yes(jobj(CFZ)),
                 obj_lookup(CFZ, "kind") = yes(jstr("zero")) then yes else no), !IO)
     ; check("verified_zero replay", no, !IO)),
    FramesPlan = [
        open_json(""),
        say_json("hello"),
        intent_model_json("m2", "responses", "subscription", model_params("m")),
        receipt_model_json("m2", 1, model_outcome("completed", billing_not_metered, [], no))
    ],
    ( load_stream(clean_stream(FramesPlan)) = tl_ok(StateP, _) ->
        EventsP = events_for_state(StateP),
        check("not_metered cost is not_metered",
            (if event_field("reply", "cost", EventsP) = yes(jobj(CFP)),
                 obj_lookup(CFP, "kind") = yes(jstr("not_metered")) then yes else no), !IO),
        check("responses payer is plan",
            (if event_field("request", "payer", EventsP) = yes(jstr("plan")) then yes else no), !IO)
     ; check("not_metered replay", no, !IO)),
    % Duplicate object keys preserve order and lookup returns the last one.
    Dup = jo([f("k", js("first")), f("k", js("second"))]),
    ( parse_ipc(clean_stream([Dup])) = ipc_ok(ipc_stream([ipc_frame(1, no, sha64, jobj(Fields))], _, _)) ->
        check("duplicate key lookup uses last occurrence",
            (if obj_lookup(Fields, "k") = yes(jstr("second")) then yes else no), !IO)
     ; check("duplicate key parse", no, !IO)).
