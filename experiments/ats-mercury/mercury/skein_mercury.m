% skein-mercury command line: replay, events and show --ipc.

:- module skein_mercury.

:- interface.

:- import_module io.

:- pred main(io::di, io::uo) is det.

:- implementation.

:- import_module bool.
:- import_module events.
:- import_module int.
:- import_module ipc.
:- import_module list.
:- import_module maybe.
:- import_module pair.
:- import_module records.
:- import_module replay.
:- import_module report.
:- import_module string.

:- type load_result
    --->    load_ok(replay_state, replay_tail, maybe(string))
    ;       load_bad(string).

:- type frames_result
    --->    frames_ok(list(replay_frame))
    ;       frames_bad(string).

main(!IO) :-
    io.command_line_arguments(Args, !IO),
    (if Args = ["replay", Path] then
        run_replay(Path, !IO)
     else if Args = ["events", Path] then
        run_events(Path, !IO)
     else if Args = ["show", "--ipc", Path] then
        run_show(Path, !IO)
     else if Args = ["show", Path] then
        run_show(Path, !IO)
     else if Args = ["context", Path] then
        run_context(Path, !IO)
     else if Args = ["request", Path, IndexStr] then
        run_request(Path, IndexStr, !IO)
     else if Args = ["request", "--intent", Path, NthStr] then
        run_request_intent(Path, NthStr, !IO)
     else if Args = ["cost" | Paths], Paths \= [] then
        run_cost(Paths, !IO)
     else
        fail_with("usage: skein-mercury replay <ipc> | events <ipc> | show --ipc <ipc> | context <ipc> | request <ipc> <record-index> | request --intent <ipc> <n> | cost <ipc>...", !IO)).

:- pred run_replay(string::in, io::di, io::uo) is det.
run_replay(Path, !IO) :-
    read_and_load(Path, Load, !IO),
    ( Load = load_ok(State, Tail, _Damage) ->
        io.write_string(write_json(replay_json(State, Tail)) ++ "\n", !IO)
    ; Load = load_bad(Msg) ->
        fail_with(Msg, !IO)
    ; fail_with("load failed", !IO)).

:- pred run_events(string::in, io::di, io::uo) is det.
run_events(Path, !IO) :-
    read_and_load(Path, Load, !IO),
    ( Load = load_ok(State, _Tail, _Damage) ->
        write_event_lines(events.events_for_state(State), !IO)
    ; Load = load_bad(Msg) ->
        fail_with(Msg, !IO)
    ; fail_with("load failed", !IO)).

:- pred run_show(string::in, io::di, io::uo) is det.
run_show(Path, !IO) :-
    read_and_load(Path, Load, !IO),
    ( Load = load_ok(State, Tail, _Damage) ->
        write_event_lines(events.events_for_state(State), !IO),
        io.write_string(write_json(replay_json(State, Tail)) ++ "\n", !IO)
    ; Load = load_bad(Msg) ->
        fail_with(Msg, !IO)
    ; fail_with("load failed", !IO)).

:- pred run_context(string::in, io::di, io::uo) is det.
run_context(Path, !IO) :-
    read_and_load(Path, Load, !IO),
    ( Load = load_ok(State, _Tail, _Damage) ->
        (if report.context_json(State) = ok(Json) then
            io.write_string(Json ++ "\n", !IO)
         else if report.context_json(State) = error(E) then
            fail_with(E, !IO)
         else
            fail_with("context failed", !IO))
    ; Load = load_bad(Msg) ->
        fail_with(Msg, !IO)
    ; fail_with("load failed", !IO)).

:- pred run_request(string::in, string::in, io::di, io::uo) is det.
run_request(Path, IndexStr, !IO) :-
    (if string.to_int(IndexStr, Index) then
        read_and_load(Path, Load, !IO),
        ( Load = load_ok(State, _Tail, _Damage) ->
            (if report.request_body(State, Index) = ok(Body) then
                io.write_string(Body, !IO)
             else if report.request_body(State, Index) = error(E) then
                fail_with(E, !IO)
             else
                fail_with("request reconstruction failed", !IO))
        ; Load = load_bad(Msg) ->
            fail_with(Msg, !IO)
        ; fail_with("load failed", !IO))
     else
        fail_with("record index must be an integer", !IO)).

:- pred run_request_intent(string::in, string::in, io::di, io::uo) is det.
run_request_intent(Path, NthStr, !IO) :-
    (if string.to_int(NthStr, Nth) then
        read_and_load(Path, Load, !IO),
        ( Load = load_ok(State, _Tail, _Damage) ->
            (if report.model_intent_index(State, Nth) = ok(Index) then
                (if report.request_body(State, Index) = ok(Body) then
                    io.write_string(Body, !IO)
                 else if report.request_body(State, Index) = error(E) then
                    fail_with(E, !IO)
                 else
                    fail_with("request reconstruction failed", !IO))
             else if report.model_intent_index(State, Nth) = error(E) then
                fail_with(E, !IO)
             else
                fail_with("intent lookup failed", !IO))
        ; Load = load_bad(Msg) ->
            fail_with(Msg, !IO)
        ; fail_with("load failed", !IO))
     else
        fail_with("intent number must be an integer", !IO)).

:- pred run_cost(list(string)::in, io::di, io::uo) is det.
run_cost(Paths, !IO) :-
    load_states(Paths, StatesRes, !IO),
    (if StatesRes = ok(States) then
        (if report.cost_json(States) = ok(Json) then
            io.write_string(Json ++ "\n", !IO)
         else if report.cost_json(States) = error(E) then
            fail_with(E, !IO)
         else
            fail_with("cost report failed", !IO))
     else if StatesRes = error(Msg) then
        fail_with(Msg, !IO)
     else
        fail_with("load failed", !IO)).

:- pred load_states(list(string)::in, maybe_error(list(replay_state))::out,
    io::di, io::uo) is det.
load_states([], ok([]), !IO).
load_states([Path | Rest], Result, !IO) :-
    read_and_load(Path, Load, !IO),
    (if Load = load_ok(State, _Tail, _Damage) then
        load_states(Rest, RestResult, !IO),
        (if RestResult = ok(States) then
            Result = ok([State | States])
         else if RestResult = error(Msg) then
            Result = error(Msg)
         else
            Result = error("load failed"))
     else if Load = load_bad(Msg) then
        Result = error(Msg)
     else
        Result = error("load failed")).

:- pred write_event_lines(list(json)::in, io::di, io::uo) is det.
write_event_lines([], !IO).
write_event_lines([Line | Rest], !IO) :-
    io.write_string(write_json(Line) ++ "\n", !IO),
    write_event_lines(Rest, !IO).

:- pred fail_with(string::in, io::di, io::uo) is det.
fail_with(Msg, !IO) :-
    io.write_string(io.stderr_stream, Msg ++ "\n", !IO),
    io.set_exit_status(1, !IO).

:- pred read_and_load(string::in, load_result::out, io::di, io::uo) is det.
read_and_load(Path, Load, !IO) :-
    read_input(Path, InputRes, !IO),
    ( InputRes = yes(Text) ->
        Load = load_ipc(Text)
     ; InputRes = no ->
        Load = load_bad("cannot read " ++ Path)
     ; Load = load_bad("cannot read " ++ Path)).

:- pred read_input(string::in, maybe(string)::out, io::di, io::uo) is det.
read_input(Path, Res, !IO) :-
    (if Path = "-" then
        io.read_file_as_string(io.stdin_stream, Result, !IO),
        ( Result = ok(Text) -> Res = yes(Text)
        ; Result = error(Partial, _) ->
            Res = (if Partial = "" then no else yes(Partial))
        ; Res = no)
     else
        io.open_input(Path, OpenRes, !IO),
        ( OpenRes = ok(Stream) ->
            io.read_file_as_string(Stream, Result, !IO),
            io.close_input(Stream, !IO),
            ( Result = ok(Text) -> Res = yes(Text)
            ; Result = error(Partial, _) ->
                Res = (if Partial = "" then no else yes(Partial))
            ; Res = no)
        ; OpenRes = error(_) ->
            Res = no
        ; Res = no)).

:- func load_ipc(string) = load_result.
load_ipc(Text) = Load :-
    (if parse_ipc(Text) = ipc_ok(Stream) then
        Stream = ipc_stream(IpcFrames, TailOpt, Failure),
        ( convert_frames(IpcFrames) = frames_ok(Frames) ->
            Tail = replay_tail_of(TailOpt, Failure),
            Partial = replay_frames_partial(Frames, Tail),
            Partial = State - Damage,
            (if Tail = replay_stream_error(Detail) then
                Load = load_bad(Detail)
             else
                Load = load_ok(State, Tail, Damage))
         ; convert_frames(IpcFrames) = frames_bad(Msg) ->
            Load = load_bad(Msg)
         ; Load = load_bad("frame conversion failed"))
     else if parse_ipc(Text) = ipc_bad(Err) then
        Load = load_bad(ipc_error_message(Err))
     else
        Load = load_bad("stream parse failed")).

:- func convert_frames(list(ipc_frame)) = frames_result.
convert_frames([]) = frames_ok([]).
convert_frames([IpcFrame | Rest]) = Res :-
    IpcFrame = ipc_frame(Seq, At, Sha, Value),
    ( parse_record(Value) = record_ok(Record) ->
        ( convert_frames(Rest) = frames_ok(Tail) ->
            Res = frames_ok([replay_frame(Seq, At, Sha, Record) | Tail])
        ; convert_frames(Rest) = frames_bad(Msg) ->
            Res = frames_bad(Msg)
        ; Res = frames_bad("frame conversion failed"))
    ; parse_record(Value) = record_error(Err) ->
        Res = frames_bad(record_error_message(Err))
    ; Res = frames_bad("record parse failed")).

:- func replay_tail_of(maybe(ipc_tail_info), maybe(string)) = replay_tail.
replay_tail_of(_, yes(Detail)) = replay_stream_error(Detail).
replay_tail_of(no, no) = replay_stream_error("missing tail message").
replay_tail_of(yes(Info), no) = Tail :-
    Info = ipc_tail_info(State, Offset, Detail),
    (if State = tail_clean then Tail = replay_clean
     else if State = tail_torn then Tail = replay_torn(Offset, Detail)
     else Tail = replay_corrupt(Offset, Detail)).

% ---------------------------------------------------------------------------
% Replay JSON output

:- func replay_json(replay_state, replay_tail) = json.
replay_json(State, Tail) = jobj([
    fld("thread", jstr(thread_id(State))),
    fld("role", maybe_str_json(thread_role(State))),
    fld("terms", maybe_terms_json(thread_terms(State))),
    fld("open_effects", jarr(map_strings(open_effects(State)))),
    fld("open_ask", maybe_open_ask_json(state_open_ask(State))),
    fld("seen_asks", jarr(map_strings(state_seen_asks(State)))),
    fld("next", next_json(next_step(State))),
    fld("awaits_reply", jbool(awaits_reply(State))),
    fld("last_call_unanswered", jbool(last_call_unanswered(State))),
    fld("turn_starts", jarr(map_ints(turn_starts(State)))),
    fld("current_turn_counts", counts_json(current_turn_counts(State))),
    fld("records", jnum(int_to_string(list.length(state_records(State))))),
    fld("tail", tail_json(Tail))
]).

:- func fld(string, json) = pair(string, json).
fld(Key, Value) = pair(Key, Value).

:- func maybe_str_json(maybe(string)) = json.
maybe_str_json(no) = jnull.
maybe_str_json(yes(S)) = jstr(S).

:- func map_strings(list(string)) = list(json).
map_strings([]) = [].
map_strings([S | Rest]) = [jstr(S) | map_strings(Rest)].

:- func map_ints(list(int)) = list(json).
map_ints([]) = [].
map_ints([N | Rest]) = [jnum(int_to_string(N)) | map_ints(Rest)].

:- func maybe_terms_json(maybe(terms)) = json.
maybe_terms_json(no) = jnull.
maybe_terms_json(yes(Terms)) = jobj(Fields) :-
    Terms = terms(Folder, _, _, Reads, Writes, Web, Search, Delegation, _,
        _, _, _, ViewNotice, Route),
    Route = route(RouteName, BaseUrl, Model, Billing, _, Effort, EffortPinned,
        Tier, _, _, _, _),
    SearchJson = (if Search = yes(Service) then
        jstr(search_service_recipient(Service)) else jnull),
    DelegationJson = (if Delegation = yes(D) then jstr(delegation_string(D)) else jnull),
    Fields = [
        fld("folder", jstr(Folder)),
        fld("reads", jarr(map_strings(Reads))),
        fld("writes", jarr(map_strings(Writes))),
        fld("web", jbool(Web)),
        fld("search", SearchJson),
        fld("delegation", DelegationJson),
        fld("route", jstr(RouteName)),
        fld("model", jstr(Model)),
        fld("base_url", jstr(BaseUrl)),
        fld("billing", jstr(billing_string(Billing))),
        fld("effort", maybe_str_json(Effort)),
        fld("effort_pinned", jbool(EffortPinned)),
        fld("tier", maybe_str_json(Tier)),
        fld("provider", jstr(route_provider(Route))),
        fld("brief", jstr(route_brief(Route))),
        fld("view_notice", maybe_str_json(ViewNotice))
    ].

:- func billing_string(billing) = string.
billing_string(billing_subscription) = "subscription".
billing_string(billing_metered) = "metered".
billing_string(billing_local) = "local".

:- func delegation_string(delegation_style) = string.
delegation_string(delegation_manual) = "manual".
delegation_string(delegation_selective) = "selective".
delegation_string(delegation_balanced) = "balanced".
delegation_string(delegation_aggressive) = "aggressive".

:- func maybe_open_ask_json(maybe(open_ask)) = json.
maybe_open_ask_json(no) = jnull.
maybe_open_ask_json(yes(Open)) = jobj(Fields) :-
    Open = open_ask(Id, Kind, Title, Facts, Choices, Waits, ToolIntent),
    KindStr = (if Kind = ask_choice then "choice" else "permission"),
    ToolFields = (if ToolIntent = yes(T) then [fld("tool_intent_id", jstr(T))] else []),
    Fields = [
        fld("id", jstr(Id)),
        fld("kind", jstr(KindStr)),
        fld("title", jstr(Title)),
        fld("facts", pairs_json(Facts)),
        fld("choices", pairs_json(Choices)),
        fld("waits", jstr(Waits))
    ] ++ ToolFields.

:- func pairs_json(list(pair(string, string))) = json.
pairs_json(Pairs) = jarr(map_pairs(Pairs)).

:- func map_pairs(list(pair(string, string))) = list(json).
map_pairs([]) = [].
map_pairs([A - B | Rest]) = [jarr([jstr(A), jstr(B)]) | map_pairs(Rest)].

:- func next_json(next_step) = json.
next_json(next_wait) = jstr("wait").
next_json(next_wait_answer) = jstr("wait_answer").
next_json(next_call_model) = jstr("call_model").
next_json(next_run_tools(Calls)) = jobj([
    fld("kind", jstr("run_tools")),
    fld("calls", jarr(map_tool_calls(Calls)))
]).

:- func map_tool_calls(list(tool_call)) = list(json).
map_tool_calls([]) = [].
map_tool_calls([Call | Rest]) = [tool_call_json(Call) | map_tool_calls(Rest)].

:- func tool_call_json(tool_call) = json.
tool_call_json(tool_call(Id, Type, tool_call_function(Name, Args))) = jobj([
    fld("id", jstr(Id)),
    fld("type", jstr(Type)),
    fld("function", jobj([
        fld("name", jstr(Name)),
        fld("arguments", jstr(Args))
    ]))
]).

:- func counts_json(pair(int, int)) = json.
counts_json(Req - Tool) = jobj([
    fld("requests", jnum(int_to_string(Req))),
    fld("tools", jnum(int_to_string(Tool)))
]).

:- func tail_json(replay_tail) = json.
tail_json(replay_clean) = jobj([fld("state", jstr("clean"))]).
tail_json(replay_torn(Offset, Detail)) = jobj([
    fld("state", jstr("torn")),
    fld("offset", jnum(int_to_string(Offset))),
    fld("detail", jstr(Detail))
]).
tail_json(replay_corrupt(Offset, Detail)) = jobj([
    fld("state", jstr("corrupt")),
    fld("offset", jnum(int_to_string(Offset))),
    fld("detail", jstr(Detail))
]).
tail_json(replay_stream_error(Detail)) = jobj([
    fld("state", jstr("error")),
    fld("detail", jstr(Detail))
]).
