% Convert replay records into v: 2 event lines matching src/events.rs.

:- module events.

:- interface.

:- import_module ipc.
:- import_module list.
:- import_module replay.

:- func events_for_state(replay_state) = list(json).

:- implementation.

:- import_module bool.
:- import_module char.
:- import_module int.
:- import_module integer.
:- import_module maybe.
:- import_module pair.
:- import_module records.
:- import_module string.

% ---------------------------------------------------------------------------
% Event builder state

:- type cost
    --->    cost_settled(integer)
    ;       cost_zero
    ;       cost_not_metered
    ;       cost_unknown.

:- type open_entry
    --->    open_entry(string, maybe(cost), string).

:- type ctx_state
    --->    ctx_state(maybe(int), int, int, int).
                % measured, estimated, outputs, rest

:- type builder
    --->    builder(
                list(open_entry),               % open steps
                maybe(pair(string, string)),    % model and base_url
                bool,                           % asked
                bool,                           % over
                bool,                           % noted
                ctx_state,                      % context
                pair(maybe(string), maybe(string)), % requested effort/tier
                maybe(string),                  % effort_used
                list(string),                   % addresses
                maybe(pair(string, integer)),   % open_search by, price
                maybe(pair(string, maybe(string))), % open_ask id, paused tool
                list(string)                    % ask_tool_ids
            ).

:- func initial_builder = builder.
initial_builder = builder([], no, no, no, no, ctx_state(no, 0, 0, 0),
    pair(no, no), no, [], no, no, []).

% ---------------------------------------------------------------------------
% Entry point

events_for_state(State) = Res :-
    Thread = thread_id(State),
    Records = state_records(State),
    Times = state_times(State),
    process_records(Records, Times, 1, Thread, no, initial_builder, BuilderOut, Bodies),
    rest_events(BuilderOut, _, RestBodies),
    RestLines = map_wrap_rest(Thread, RestBodies),
    Res = Bodies ++ RestLines.

:- func wrap_rest(string, json) = json.
wrap_rest(Thread, Body) = line_json(Thread, no, no, Body).

:- pred process_records(list(record)::in, list(maybe(int))::in, int::in, string::in,
    maybe(string)::in, builder::in, builder::out, list(json)::out) is det.
process_records([], _, _, _, _, Builder, Builder, []).
process_records([Record | Rest], Times, Seq, Thread, TermsPayer, Builder0, BuilderOut, Out) :-
    split_time(Times) = At - TimeRest,
    step_record(Record, TermsPayer, Builder0, Builder1, Bodies),
    TermsPayer1 = payer_after_record(Record, TermsPayer),
    Lines = map_wrap_event(Thread, Seq, At, Bodies),
    process_records(Rest, TimeRest, Seq + 1, Thread, TermsPayer1, Builder1, BuilderOut, RestLines),
    Out = Lines ++ RestLines.

:- func payer_after_record(record, maybe(string)) = maybe(string).
payer_after_record(Record, Old) = Res :-
    (if Record = rec_terms(T) then
        T = terms(_, _, _, _, _, _, _, _, _, _, _, _, _, Route),
        Route = route(_, _, _, Billing, _, _, _, _, _, _, _, _),
        Res = yes(payer_string(Billing))
     else
        Res = Old
    ).

:- func split_time(list(maybe(int))) = pair(maybe(int), list(maybe(int))).
split_time([T | R]) = T - R.
split_time([]) = no - [].

:- func wrap_event(string, int, maybe(int), json) = json.
wrap_event(Thread, Seq, At, Body) = line_json(Thread, yes(Seq), At, Body).

:- func line_json(string, maybe(int), maybe(int), json) = json.
line_json(Thread, SeqOpt, AtOpt, Body) = Res :-
    (if Body = jobj(EventFields) then
        SeqFields = (if SeqOpt = yes(Seq) then [pair("seq", jnum(int_to_string(Seq)))] else []),
        AtFields = (if AtOpt = yes(At) then [pair("at", jnum(int_to_string(At)))] else []),
        Fields = [pair("v", jnum("2")), pair("thread", jstr(Thread))] ++
            SeqFields ++ AtFields ++ EventFields,
        Res = jobj(Fields)
     else
        Res = Body).

:- func ev(string, list(pair(string, json))) = json.
ev(Name, Fields) = jobj([pair("event", jstr(Name)) | Fields]).

:- func fld(string, json) = pair(string, json).
fld(Key, Value) = pair(Key, Value).

% ---------------------------------------------------------------------------
% Record step

:- pred step_record(record::in, maybe(string)::in, builder::in, builder::out,
    list(json)::out) is det.
step_record(Record, TermsPayer, Builder0, BuilderOut, Bodies) :-
    Builder0 = builder(Open, Model, Asked, Over, Noted, Ctx0, Requested,
        EffortUsed, Addresses0, OpenSearch, OpenAsk, AskToolIds),
    Ctx1 = context_take(Record, Ctx0),
    Addresses1 = Addresses0 ++ new_addresses(Record),
    (if Record = rec_open(open_rec(_, _, _, Role, Version, Forked)) then
        Fields = [
            fld("role", maybe_str_json(Role)),
            fld("version", maybe_str_json(Version)),
            fld("forked_from", maybe_fork_json(Forked))
        ],
        Bodies = [ev("began", Fields)],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds)
     else if Record = rec_terms(Terms) then
        Bodies = [terms_event(Terms)],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            no, Addresses1, OpenSearch, OpenAsk, AskToolIds)
     else if Record = rec_say(Say) then
        Say = say_rec(Text, By, Piped, Pictures, Note, _, _, _),
        Midway = (if Noted = yes then yes
                  else if Note = yes(_), Asked = yes, Over = no then yes else no),
        Noted1 = (if Note = yes(_) then yes else no),
        (if Midway = yes then
            lost_events(builder(Open, Model, Asked, Over, Noted1, Ctx1,
                Requested, EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds),
                Builder1, LostBodies, _)
         else
            rest_events(builder(Open, Model, Asked, Over, Noted1, Ctx1,
                Requested, EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds),
                Builder1, LostBodies)),
        Builder1 = builder(Open1, Model1, _, _, _, Ctx2, Requested1,
            EffortUsed1, Addresses2, OpenSearch1, OpenAsk1, AskToolIds1),
        PictureJson = map_pictures(Pictures),
        PictureFields = (if PictureJson = [] then [] else [fld("pictures", jarr(PictureJson))]),
        SaidFields = [
            fld("text", jstr(Text)),
            fld("by", maybe_speaker_json(By)),
            fld("piped", maybe_str_json(Piped))
        ] ++ PictureFields ++ [
            fld("note", maybe_str_json(Note)),
            fld("midway", jbool(Midway))
        ],
        Bodies = LostBodies ++ [ev("said", SaidFields)],
        BuilderOut = builder(Open1, Model1, yes, no, Noted1, Ctx2, Requested1,
            EffortUsed1, Addresses2, OpenSearch1, OpenAsk1, AskToolIds1)
     else if Record = rec_intent(intent_rec(Id, Effect)) then
        (if Effect = eff_model(M) then
            lost_events(builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
                EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds),
                Builder1, LostBodies, _),
            Builder1 = builder(Open1, Model1, Asked1, _, _, Ctx2, Requested1,
                EffortUsed1, Addresses2, OpenSearch1, OpenAsk1, AskToolIds1),
            request_events(Id, M, TermsPayer, builder(Open1, Model1, Asked1, no, no, Ctx2,
                Requested1, EffortUsed1, Addresses2, OpenSearch1, OpenAsk1, AskToolIds1),
                BuilderOut, RequestBodies),
            Bodies = LostBodies ++ RequestBodies
         else if Effect = eff_tool(Call) then
            tool_intent_events(Id, Call,
                builder(Open, Model, Asked, no, Noted, Ctx1, Requested,
                    EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds),
                BuilderOut, Bodies)
         else if Effect = eff_search(Sent) then
            Sent = search_sent(By, _, _, PriceUsd),
            Price = (if parse_usd_decimal(PriceUsd, no) = yes(P) then P else integer.zero),
            Bodies = [],
            BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
                EffortUsed, Addresses1, yes(By - Price), OpenAsk, AskToolIds)
         else
            Bodies = [],
            BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
                EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds))
     else if Record = rec_receipt(receipt_rec(Id, Ms, Outcome)) then
        Open1 = remove_open(Open, Id),
        receipt_events(Id, Ms, Outcome,
            builder(Open1, Model, Asked, Over, Noted, Ctx1, Requested,
                EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds),
            BuilderOut, Bodies)
     else if Record = rec_not_copied(not_copied_rec(Files, Bytes)) then
        Bodies = [ev("not_copied", [fld("files", jnum(int_to_string(Files))),
            fld("bytes", jnum(int_to_string(Bytes)))])],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds)
     else if Record = rec_changed(changed_rec(Id, Files, Doubt, Ignored, Lost)) then
        FileJson = map_changes(Files),
        Fields = [
            fld("id", jstr(Id)),
            fld("files", jarr(FileJson)),
            fld("doubt", maybe_str_json(Doubt)),
            fld("ignored", jarr(map_json_strings(Ignored))),
            fld("lost", jarr(map_json_strings(Lost)))
        ],
        Bodies = [ev("changed", Fields)],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds)
     else if Record = rec_page(_) ; Record = rec_search(_) then
        Bodies = [],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds)
     else if Record = rec_shortened(shortened_rec(Kept)) then
        KeptFields = (if Kept = yes(newest(_, Tokens)) then
            [fld("kept_tokens", jnum(int_to_string(Tokens)))] else []),
        Bodies = [ev("shortened", KeptFields)],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds)
     else if Record = rec_undone(undone_rec(Files, AskedText, Commands)) then
        Fields = [
            fld("files", jarr(map_json_strings(Files))),
            fld("asked", jstr(AskedText)),
            fld("commands", jarr(map_json_strings(Commands)))
        ],
        Bodies = [ev("undone", Fields)],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds)
     else if Record = rec_end(end_rec(Why, Detail)) then
        lost_events(builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds),
            Builder1, LostBodies, _),
        Builder1 = builder(Open1, Model1, Asked1, _, _, Ctx2, Requested1,
            EffortUsed1, Addresses2, OpenSearch1, OpenAsk1, AskToolIds1),
        (if Why = why_stopped then
            EndBody = ev("stopped", [
                fld("reason", jstr("owner")),
                fld("by_user", jbool(stopped_by_user(Detail))),
                fld("why", jstr(plain_error(Detail)))
            ])
         else if Why = why_limit then
            EndBody = ev("stopped", [
                fld("reason", jstr("limit")),
                fld("by_user", jbool(no)),
                fld("why", jstr(plain_error(Detail)))
            ])
         else
            EndBody = failed_event(plain_error(Detail), stopped_by_user(Detail), no, no)),
        Bodies = LostBodies ++ [EndBody],
        BuilderOut = builder(Open1, Model1, Asked1, yes, Noted, Ctx2, Requested1,
            EffortUsed1, Addresses2, OpenSearch1, OpenAsk1, AskToolIds1)
     else if Record = rec_ask(ask_rec(Id, Kind, Title, Facts, Choices, Waits, ToolIntent)) then
        Fields = [
            fld("id", jstr(Id)),
            fld("kind", jstr(ask_kind_string(Kind))),
            fld("title", jstr(Title)),
            fld("facts", pairs_json(Facts)),
            fld("choices", pairs_json(Choices)),
            fld("waits", jstr(Waits))
        ],
        Bodies = [ev("ask", Fields)],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            EffortUsed, Addresses1, OpenSearch, yes(Id - ToolIntent), AskToolIds)
     else if Record = rec_answer(answer_rec(Id, Choice, Text, Granted)) then
        ChoiceFields = (if Choice = yes(Index) then
            [fld("choice", jnum(int_to_string(Index + 1)))] else []),
        GrantedFields = (if Granted = yes(G) then [fld("granted", jstr(G))] else []),
        Fields = [fld("id", jstr(Id))] ++ ChoiceFields ++
            [fld("text", jstr(Text))] ++ GrantedFields,
        Bodies = [ev("answered", Fields)],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            EffortUsed, Addresses1, OpenSearch, no, AskToolIds)
     else if Record = rec_withdraw(withdraw_rec(Id, Why)) then
        Bodies = [ev("withdrawn", [fld("id", jstr(Id)), fld("why", jstr(Why))])],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            EffortUsed, Addresses1, OpenSearch, no, AskToolIds)
     else
        Bodies = [],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx1, Requested,
            EffortUsed, Addresses1, OpenSearch, OpenAsk, AskToolIds)).

:- func remove_open(list(open_entry), string) = list(open_entry).
remove_open([], _) = [].
remove_open([Entry | Rest], Id) = Res :-
    Entry = open_entry(EntryId, _, _),
    (if EntryId = Id then
        Res = remove_open(Rest, Id)
     else
        Res = [Entry | remove_open(Rest, Id)]).

:- func new_addresses(record) = list(string).
new_addresses(Record) = Res :-
    (if Record = rec_say(say_rec(_, _, _, _, _, _, Offers, _)) then Res = Offers
     else if Record = rec_page(page_rec(_, _, _, _, _, _, _, _, _, _, _, Links)) then Res = Links
     else if Record = rec_search(search_rec(_, _, _, _, _, _, _, _, _, Links)) then Res = Links
     else Res = []).

% ---------------------------------------------------------------------------
% Lost and rest

:- pred lost_events(builder::in, builder::out, list(json)::out, maybe(string)::out) is det.
lost_events(Builder0, BuilderOut, Events, Last) :-
    Builder0 = builder(Open, Model, Asked, Over, Noted, Ctx, Requested,
        EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds),
    SearchEvents = (if OpenSearch = yes(By - Price) then
        [ev("search", [fld("by", jstr(By)), fld("price", pico_json(Price))])]
     else []),
    LostEvents = map_open_lost(Open),
    Last = last_open_description(Open),
    Events = SearchEvents ++ LostEvents,
    BuilderOut = builder([], Model, Asked, Over, Noted, Ctx, Requested,
        EffortUsed, Addresses, no, OpenAsk, AskToolIds).

:- func open_to_lost(open_entry) = json.
open_to_lost(open_entry(Id, CostOpt, Why)) =
    ev("lost", [fld("id", jstr(Id)), fld("cost", maybe_cost_json(CostOpt)),
        fld("why", jstr(Why))]).

:- func last_open_description(list(open_entry)) = maybe(string).
last_open_description(Open) = Res :-
    (if Open = [] then Res = no
     else Res = last_open_desc(last_open(Open))).

:- func last_open_desc(open_entry) = maybe(string).
last_open_desc(open_entry(_, _, Why)) = yes(Why).

:- func last_open(list(open_entry)) = open_entry.
last_open(Open) = Res :-
    (if Open = [X] then Res = X
     else if Open = [_ | Rest] then Res = last_open(Rest)
     else Res = open_entry("", no, "")).

:- pred rest_events(builder::in, builder::out, list(json)::out) is det.
rest_events(Builder0, BuilderOut, Events) :-
    Builder0 = builder(Open, Model, Asked, Over, Noted, Ctx, Requested,
        EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds),
    (if OpenAsk = yes(_ - Paused) then
        Open1 = (if Paused = yes(ToolId) then remove_open(Open, ToolId) else Open),
        Builder1 = builder(Open1, Model, Asked, Over, Noted, Ctx, Requested,
            EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds),
        lost_events(Builder1, BuilderOut, Events, _)
     else
        lost_events(Builder0, Builder1, LostBodies, Last),
        Builder1 = builder(Open1, Model1, Asked1, Over1, Noted1, Ctx1, Requested1,
            EffortUsed1, Addresses1, OpenSearch1, OpenAsk1, AskToolIds1),
        (if Asked1 = yes, (Over1 = no ; Last = yes(_)) then
            Why = (if Last = yes(W) then W else "the thread ended before there was an answer"),
            Stopped = ev("stopped", [
                fld("reason", jstr("broke_off")),
                fld("by_user", jbool(no)),
                fld("why", jstr(Why))
            ]),
            Events = LostBodies ++ [Stopped],
            BuilderOut = builder(Open1, Model1, Asked1, yes, Noted1, Ctx1, Requested1,
                EffortUsed1, Addresses1, OpenSearch1, OpenAsk1, AskToolIds1)
         else
            Events = LostBodies,
            BuilderOut = Builder1)).

% ---------------------------------------------------------------------------
% Request and tool intents

:- pred request_events(string::in, model_request::in, maybe(string)::in,
    builder::in, builder::out, list(json)::out) is det.
request_events(Id, ModelReq, TermsPayer, Builder0, BuilderOut, Events) :-
    Builder0 = builder(Open, Model, Asked, Over, Noted, Ctx, _,
        EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds),
    ModelReq = model_request(Api, BaseUrl, Billing, _, Params, _, _, _),
    ModelName = (if json_lookup(Params, "model") = yes(jstr(M)) then M
                 else "an unknown model"),
    Requested = pair(
        nested_param_str(Params, "reasoning", "effort"),
        json_lookup_str(Params, "service_tier")),
    (if Model = no then
        ModelEvent = [ev("model", [fld("model", jstr(ModelName)),
            fld("base_url", jstr(BaseUrl))])],
        Model1 = yes(ModelName - BaseUrl)
     else if Model = yes(ModelName - BaseUrl) then
        ModelEvent = [],
        Model1 = Model
     else
        ModelEvent = [ev("model", [fld("model", jstr(ModelName)),
            fld("base_url", jstr(BaseUrl))])],
        Model1 = yes(ModelName - BaseUrl)),
    Payer = (if Billing = yes(B) then payer_string(B)
             else if TermsPayer = yes(P) then P
             else "not_recorded"),
    MayCost = (if Api = api_chat then yes else no),
    OpenCost = (if MayCost = yes then cost_unknown else cost_not_metered),
    Why = lost_why_model(Payer),
    Events = ModelEvent ++ [ev("request", [fld("id", jstr(Id)), fld("payer", jstr(Payer))])],
    BuilderOut = builder(Open ++ [open_entry(Id, yes(OpenCost), Why)], Model1,
        Asked, Over, Noted, Ctx, Requested, EffortUsed, Addresses, OpenSearch,
        OpenAsk, AskToolIds).

:- func lost_why_model(string) = string.
lost_why_model(Payer) = Res :-
    (if Payer = "local" then
        Res = "request interrupted; delivery and outcome unknown"
     else if Payer = "plan" then
        Res = "request interrupted; delivery and plan usage unknown"
     else
        Res = "request interrupted; delivery and cost unknown"
    ).

:- func nested_param_str(json, string, string) = maybe(string).
nested_param_str(Params, Outer, Inner) = Res :-
    (if json_lookup(Params, Outer) = yes(OuterVal),
         json_lookup(OuterVal, Inner) = yes(jstr(S)) then
        Res = yes(S)
     else
        Res = no).

:- func json_lookup_str(json, string) = maybe(string).
json_lookup_str(Value, Key) = Res :-
    (if json_lookup(Value, Key) = yes(jstr(S)) then Res = yes(S) else Res = no).

:- func payer_string(billing) = string.
payer_string(billing_subscription) = "plan".
payer_string(billing_metered) = "metered".
payer_string(billing_local) = "local".

:- pred tool_intent_events(string::in, tool_call::in, builder::in, builder::out,
    list(json)::out) is det.
tool_intent_events(Id, Call, Builder0, BuilderOut, Events) :-
    Builder0 = builder(Open, Model, Asked, _, Noted, Ctx, Requested,
        EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds),
    Call = tool_call(_, _, tool_call_function(Name, Arguments)),
    (if Name = "ask_user" then
        Events = [],
        BuilderOut = builder(Open, Model, Asked, no, Noted, Ctx, Requested,
            EffortUsed, Addresses, OpenSearch, OpenAsk, [Id | AskToolIds])
     else
        Key = tool_argument_key(Name),
        Args = (if parse_json_text(Arguments) = yes(V) then V else jnull),
        ArgFromKey = (if json_lookup(Args, Key) = yes(jstr(S)) then S else Arguments),
        Arg1 = ArgFromKey,
        Arg2 = (if Name = "open" then
            (if requested_address(Arguments, Addresses) = yes(A) then A else Arg1)
            else Arg1),
        Arg3 = (if Name = "search" then
            (if requested_queries(Arguments) = yes(Q) then Q else Arg2)
            else Arg2),
        (if Name = "delegate" then
            Assignments = subagents_read(Arguments),
            Names = join_commas(map_assignment_names(Assignments)),
            Arg4 = (if Names = "" then Arg3 else Names)
         else
            Assignments = [],
            Arg4 = Arg3),
        SubFields = (if Assignments = [] then []
            else [fld("subagents", jarr(map_assignments(Assignments)))]),
        Fields = [
            fld("id", jstr(Id)),
            fld("name", jstr(Name)),
            fld("argument", jstr(Arg4))
        ] ++ SubFields,
        Events = [ev("tool", Fields)],
        BuilderOut = builder(Open ++ [open_entry(Id, no,
            "command interrupted; execution and outcome unknown")], Model,
            Asked, no, Noted, Ctx, Requested, EffortUsed, Addresses, OpenSearch,
            OpenAsk, AskToolIds)).

:- func tool_argument_key(string) = string.
tool_argument_key(Name) = Res :-
    (if Name = "exec" then Res = "command"
     else if Name = "read" then Res = "path"
     else if Name = "ask_user" then Res = "title"
     else Res = "").

:- func requested_address(string, list(string)) = maybe(string).
requested_address(Arguments, Known) = Res :-
    (if parse_json_text(Arguments) = yes(Args),
         json_lookup(Args, "number") = yes(V),
         parse_json_u64(V) = yes(Number),
         Number >= 1,
         list_nth_maybe(Known, Number - 1) = yes(Addr) then
        Res = yes(Addr)
     else
        Res = no).

:- func list_nth_maybe(list(T), int) = maybe(T).
list_nth_maybe(List, N) = Res :-
    (if N < 0 then Res = no
     else if List = [] then Res = no
     else if List = [X | _], N = 0 then Res = yes(X)
     else if List = [_ | Rest] then Res = list_nth_maybe(Rest, N - 1)
     else Res = no).

% ---------------------------------------------------------------------------
% Receipts

:- pred receipt_events(string::in, int::in, outcome::in, builder::in, builder::out,
    list(json)::out) is det.
receipt_events(Id, Ms, Outcome, Builder0, BuilderOut, Events) :-
    Builder0 = builder(Open, Model, Asked, Over, Noted, Ctx, Requested,
        EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds),
    (if Outcome = out_model(Reply) then
        Reply = model_reply(Status, HttpStatus, _, _, ResponseEffort, ResponseTier,
            _, PromptTokens, CachedTokens, CacheWrite, CompletionTokens, _,
            BillingOutcome, Text, ToolCalls, _, _, AgainIn, _, Error),
        (if Status = reply_not_sent then
            Why = (if reply_problem(Reply) = yes(W) then W else "nothing was sent"),
            Stopped = (if Error = yes(E) then stopped_by_user(E) else no),
            Events = [failed_event(Why, Stopped, yes(Id), yes)],
            BuilderOut = builder(Open, Model, Asked, yes, Noted, Ctx, Requested,
                EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds)
         else
            deviations(Requested, ResponseEffort, ResponseTier) = DeviationResult,
            DeviationResult = dev(UsedEffort, Differs, DiffersKind),
            ReplyFields = [
                fld("id", jstr(Id)),
                fld("ms", jnum(int_to_string(Ms))),
                fld("text", jstr(Text)),
                fld("cost", cost_json(cost_of_billing(BillingOutcome))),
                fld("tokens_in", maybe_int_json(PromptTokens)),
                fld("tokens_cached", maybe_int_json(CachedTokens)),
                fld("tokens_cache_written", maybe_int_json(CacheWrite)),
                fld("tokens_out", maybe_int_json(CompletionTokens)),
                fld("context_measured", maybe_int_json(ctx_measured(Ctx))),
                fld("context_estimated", jnum(int_to_string(ctx_estimated(Ctx)))),
                fld("effort_used", maybe_str_json(UsedEffort)),
                fld("differs", maybe_str_json(Differs))
            ] ++ differs_kind_fields(DiffersKind),
            ReplyEvent = ev("reply", ReplyFields),
            (if AgainIn = yes(Seconds) then
                HttpPart = (if HttpStatus = yes(H) then "HTTP " ++ int_to_string(H) else ""),
                SaidPart = (if Error = yes(E), E \= "" then ": " ++ plain_error(E) else ""),
                Busy = ev("busy", [fld("why", jstr(HttpPart ++ SaidPart)),
                    fld("seconds", jnum(int_to_string(Seconds)))]),
                Events = [ReplyEvent, Busy],
                BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx, Requested,
                    UsedEffort, Addresses, OpenSearch, OpenAsk, AskToolIds)
             else
                (if reply_problem(Reply) = yes(Why) then
                    IsOwn = (if Status = reply_incomplete ; Status = reply_no_reply ;
                                Status = reply_not_sent then yes else no),
                    Stopped = (if IsOwn = yes, Error = yes(E) then
                        stopped_by_user(E) else no),
                    Events = [ReplyEvent, failed_event(Why, Stopped, no, no)],
                    BuilderOut = builder(Open, Model, Asked, yes, Noted, Ctx,
                        Requested, UsedEffort, Addresses, OpenSearch, OpenAsk,
                        AskToolIds)
                 else if ToolCalls = [] then
                    Events = [ReplyEvent, ev("finished", [])],
                    BuilderOut = builder(Open, Model, Asked, yes, Noted, Ctx,
                        Requested, UsedEffort, Addresses, OpenSearch, OpenAsk,
                        AskToolIds)
                 else
                    Events = [ReplyEvent],
                    BuilderOut = builder(Open, Model, Asked, yes, Noted, Ctx,
                        Requested, UsedEffort, Addresses, OpenSearch, OpenAsk,
                        AskToolIds))))
     else if Outcome = out_tool(Tool) then
        (if list.member(Id, AskToolIds) then
            Events = [],
            BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx, Requested,
                EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds)
         else
            Events = [tool_end_event(Id, Ms, Tool)],
            BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx, Requested,
                EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds))
     else if Outcome = out_search(End) then
        End = search_ended(Sent, _, _, _, _),
        By = (if OpenSearch = yes(Pair), Sent = yes then yes(Pair) else no),
        (if By = yes(ByName - Price) then
            Events = [ev("search", [fld("by", jstr(ByName)),
                fld("price", pico_json(Price))])]
         else
            Events = []),
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx, Requested,
            EffortUsed, Addresses, no, OpenAsk, AskToolIds)
     else if Outcome = out_renewal(_, Error) then
        (if Error = yes(E) then
            Events = [failed_event(plain_error(E), stopped_by_user(E), no, no)],
            BuilderOut = builder(Open, Model, Asked, yes, Noted, Ctx, Requested,
                EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds)
         else
            Events = [ev("renewed", [])],
            BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx, Requested,
                EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds))
     else
        Events = [],
        BuilderOut = builder(Open, Model, Asked, Over, Noted, Ctx, Requested,
            EffortUsed, Addresses, OpenSearch, OpenAsk, AskToolIds)).

:- func failed_event(string, bool, maybe(string), bool) = json.
failed_event(Why, Stopped, IdOpt, NotSent) = Body :-
    StoppedFields = (if Stopped = yes then [fld("stopped", jbool(yes))] else []),
    IdFields = (if IdOpt = yes(Id) then [fld("id", jstr(Id))] else []),
    NotSentFields = (if NotSent = yes then [fld("not_sent", jbool(yes))] else []),
    Fields = [fld("why", jstr(Why))] ++ StoppedFields ++ IdFields ++ NotSentFields,
    Body = ev("failed", Fields).

:- type dev_result
    --->    dev(maybe(string), maybe(string), maybe(deviation_kind)).

:- type deviation_kind
    --->    deviation_mismatch
    ;       deviation_info.

:- func deviations(pair(maybe(string), maybe(string)), maybe(string), maybe(string)) = dev_result.
deviations(Requested, ResponseEffort, ResponseTier) = Res :-
    Requested = WantedEffort - WantedTier,
    (if WantedEffort = yes(Asked), ResponseEffort = yes(Says), Asked \= Says then
        Mismatch1 = yes,
        Diff1 = ["effort " ++ Asked ++ " was requested, but the provider reports " ++ Says],
        Used = no
     else if WantedEffort = no, ResponseEffort = yes(Says) then
        Mismatch1 = no,
        Diff1 = [],
        Used = yes(Says)
     else
        Mismatch1 = no,
        Diff1 = [],
        Used = no),
    (if WantedTier = yes(AskedRaw), ResponseTier = yes(SaysRaw) then
        Asked2 = same_tier(AskedRaw),
        Says2 = same_tier(SaysRaw),
        (if Asked2 \= Says2 then
            Mismatch2 = yes,
            Info2 = no,
            Diff2 = ["the " ++ Asked2 ++ " tier was requested, but the provider reports " ++ Says2]
         else
            Mismatch2 = no, Info2 = no, Diff2 = [])
     else if WantedTier = no, ResponseTier = yes(SaysRaw3) then
        Says3 = same_tier(SaysRaw3),
        (if Says3 \= "default", Says3 \= "auto" then
            Mismatch2 = no,
            Info2 = yes,
            Diff2 = ["no tier was requested, but the provider reports " ++ Says3]
         else
            Mismatch2 = no, Info2 = no, Diff2 = [])
     else
        Mismatch2 = no, Info2 = no, Diff2 = []),
    AllDiff = Diff1 ++ Diff2,
    Differs = (if AllDiff = [] then no else yes(join_sep(AllDiff, "; "))),
    (if Mismatch1 = yes ; Mismatch2 = yes then
        Kind = yes(deviation_mismatch)
     else if Info2 = yes then
        Kind = yes(deviation_info)
     else
        Kind = no),
    Res = dev(Used, Differs, Kind).

:- func same_tier(string) = string.
same_tier(T) = Res :-
    (if T = "fast" then Res = "priority"
     else if T = "standard" then Res = "default"
     else Res = T).

:- func differs_kind_fields(maybe(deviation_kind)) = list(pair(string, json)).
differs_kind_fields(no) = [].
differs_kind_fields(yes(deviation_mismatch)) = [fld("differs_kind", jstr("mismatch"))].
differs_kind_fields(yes(deviation_info)) = [fld("differs_kind", jstr("info"))].

% ---------------------------------------------------------------------------
% Errors and reply problems

:- func split_parts(string) = maybe(pair(string, string)).
split_parts(Error) = Res :-
    (if string.sub_string_search(Error, ": ", At) then
        Code = take_string(At, Error),
        Words = drop_string(At + 2, Error),
        (if is_error_code(Code) = yes then Res = yes(Code - Words) else Res = no)
     else
        Res = no).

:- func is_error_code(string) = bool.
is_error_code(Code) = Res :-
    (if Code = "" then
        Res = no
     else if has_underscore(string.to_char_list(Code)) = yes then
        Res = all_code_chars(string.to_char_list(Code))
     else
        Res = no).

:- func has_underscore(list(char)) = bool.
has_underscore([]) = no.
has_underscore([C | Rest]) = B :-
    (if char.to_int(C) = 95 then B = yes else B = has_underscore(Rest)).

:- func all_code_chars(list(char)) = bool.
all_code_chars([]) = yes.
all_code_chars([C | Rest]) = Res :-
    N = char.to_int(C),
    (if N = 95 ; (N >= 97, N =< 122) then Res = all_code_chars(Rest) else Res = no).

:- func plain_error(string) = string.
plain_error(Error) = Res :-
    (if split_parts(Error) = yes(_ - Words) then Res = Words else Res = Error).

:- func error_code(string) = maybe(string).
error_code(Error) = Res :-
    (if split_parts(Error) = yes(Code - _) then Res = yes(Code) else Res = no).

:- func stopped_by_user(string) = bool.
stopped_by_user(Error) = Res :-
    (if error_code(Error) = yes("stopped_by_owner") then
        Res = yes
     else if starts_with(Error, "you stopped it") = yes then
        Res = yes
     else
        Res = no).

:- func reply_problem(model_reply) = maybe(string).
reply_problem(Reply) = Res :-
    Reply = model_reply(Status, HttpStatus, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, Error),
    Said = (if Error = yes(E), E \= "" then yes(plain_error(E)) else no),
    Http = (if Status = reply_refused, HttpStatus = yes(H) then yes(H) else no),
    (if Http = yes(H1), Said = yes(E1) then
        Res = yes("the provider rejected the request, HTTP " ++ int_to_string(H1) ++ ": " ++ E1)
     else if Http = yes(H2) then
        Res = yes("the provider rejected the request, HTTP " ++ int_to_string(H2))
     else if Said = yes(E2) then
        Res = yes(E2)
     else if Status = reply_completed then
        Res = no
     else
        Res = yes("the last request returned no usable response")).

% ---------------------------------------------------------------------------
% Context accounting

:- func ctx_measured(ctx_state) = maybe(int).
ctx_measured(ctx_state(M, _, _, _)) = M.

:- func ctx_estimated(ctx_state) = int.
ctx_estimated(ctx_state(_, E, _, _)) = E.

:- func add_ctx(ctx_state, int) = ctx_state.
add_ctx(ctx_state(M, E, O, R), Bytes) = ctx_state(M, E + Tok, O, R + Tok) :-
    Tok = (Bytes + 3) / 4.

:- func take_measured(maybe(int)) = pair(int, maybe(int)).
take_measured(yes(M)) = pair(M, no).
take_measured(no) = pair(0, no).

:- func context_take(record, ctx_state) = ctx_state.
context_take(Record, Ctx0) = Ctx :-
    (if Record = rec_terms(terms(_, System, Guidance, _, _, _, _, _, _, _, _, _, _, _)) then
        Ctx1 = (if Ctx0 = ctx_state(no, 0, 0, 0) then
            add_ctx(Ctx0, len_opt(System) + len_opt(Guidance)) else Ctx0),
        Ctx1 = ctx_state(M1, E1, O1, R1),
        Measured = (if M1 = yes(M) then M else 0),
        Ctx = ctx_state(no, E1 + Measured, O1, R1)
     else if Record = rec_say(say_rec(Text, _, Piped, Pictures, _, _, _, _)) then
        Ctx1 = add_ctx(Ctx0, string.length(Text) + len_opt(Piped)),
        Ctx1 = ctx_state(M1, E1, O1, R1),
        Shown = list.length(Pictures) * 2000,
        Ctx = ctx_state(M1, E1 + Shown, O1 + Shown, R1)
     else if Record = rec_receipt(receipt_rec(_, _, out_tool(tool_result(_, _, Content, _)))) then
        Ctx1 = add_ctx(Ctx0, string.length(Content)),
        Ctx1 = ctx_state(M1, E1, O1, R1),
        ShortenedLen = (if shortened_len(Content, yes) = yes(N) then N else 0),
        Saved = (if string.length(Content) >= ShortenedLen then
            (string.length(Content) - ShortenedLen) / 4 else 0),
        Ctx = ctx_state(M1, E1, O1 + Saved, imax(0, R1 - Saved))
     else if Record = rec_shortened(shortened_rec(Kept)) then
        Ctx0 = ctx_state(M0, E0, O0, R0),
        Measured = (if M0 = yes(M) then M else 0),
        All = E0 + Measured,
        KeptTokens = (if Kept = yes(newest(_, Tokens)) then Tokens else 0),
        Gone = (if O0 >= KeptTokens then O0 - KeptTokens else 0),
        NewEstimated = imax((if All >= Gone then All - Gone else 0), R0 + KeptTokens),
        Ctx = ctx_state(no, NewEstimated, KeptTokens, R0)
     else if Record = rec_undone(undone_rec(Files, AskedText, _)) then
        FileBytes = sum_file_bytes(Files, 0),
        Ctx = add_ctx(Ctx0, 130 + string.length(AskedText) + FileBytes)
     else if Record = rec_receipt(receipt_rec(_, _, out_model(Reply))) then
        Reply = model_reply(Status, _, _, _, _, _, _, PromptTokens, _, _, CompletionTokens,
            _, _, Text, Calls, _, _, _, _, _),
        (if Status = reply_completed then
            CallArgs = sum_call_args(Calls, 0),
            Ctx1 = add_ctx(Ctx0, string.length(Text) + CallArgs),
            Ctx1 = ctx_state(_, E1, O1, R1),
            (if PromptTokens = yes(Sent) then
                Completion = (if CompletionTokens = yes(C) then C else 0),
                Est = (if CompletionTokens = yes(_) then 0
                       else (string.length(Text) + CallArgs + 3) / 4),
                Ctx = ctx_state(yes(Sent + Completion), Est, O1, R1)
             else
                Ctx = ctx_state(no, E1, O1, R1))
         else
            Ctx = Ctx0)
     else
        Ctx = Ctx0).

:- func imax(int, int) = int.
imax(A, B) = (if A >= B then A else B).

:- func len_opt(maybe(string)) = int.
len_opt(no) = 0.
len_opt(yes(S)) = string.length(S).

:- func sum_file_bytes(list(string), int) = int.
sum_file_bytes([], Acc) = Acc.
sum_file_bytes([F | Rest], Acc) = sum_file_bytes(Rest, Acc + string.length(F) + 2).

:- func sum_call_args(list(tool_call), int) = int.
sum_call_args([], Acc) = Acc.
sum_call_args([tool_call(_, _, tool_call_function(_, Args)) | Rest], Acc) =
    sum_call_args(Rest, Acc + string.length(Args)).

:- func shortened_len(string, bool) = maybe(int).
shortened_len(Content, ByUser) = Res :-
    (if parse_json_text(Content) = yes(Value),
         Value = jobj(_),
         json_lookup(Value, "output") = yes(jstr(Output)),
         string.length(Output) > 300 then
        Lines = count_lines(Output),
        Omitted = (if json_lookup(Value, "omitted_bytes") = yes(V),
                       parse_json_u64(V) = yes(N) then yes(N) else no),
        Replacement = shortened_output_text(Lines, string.length(Output), Omitted, ByUser),
        Value1 = json_set_key(Value, "output", jstr(Replacement)),
        Value2 = json_remove_key(Value1, "omitted_bytes"),
        Res = yes(string.length(write_json(Value2)))
     else
        Res = no).

:- func shortened_output_text(int, int, maybe(int), bool) = string.
shortened_output_text(Lines, Bytes, Omitted, ByUser) = Text :-
    More = (if Omitted = yes(N) then
        ", plus " ++ int_to_string(N) ++ " previously truncated bytes" else ""),
    Actor = (if ByUser = yes then "the user" else "Skein"),
    Text = "[from Skein: " ++ int_to_string(Lines) ++ " lines, " ++
        int_to_string(Bytes) ++ " bytes" ++ More ++ " omitted by " ++ Actor ++
        " to free context. Re-read any needed lines.]".

:- func count_lines(string) = int.
count_lines(S) = Res :-
    Chars = string.to_char_list(S),
    (if Chars = [] then
        Res = 0
     else
        Newlines = count_newlines(Chars, 0),
        EndsNewline = (if last_char(Chars) = '\n' then yes else no),
        Res = (if EndsNewline = yes then Newlines else Newlines + 1)).

:- func count_newlines(list(char), int) = int.
count_newlines([], Acc) = Acc.
count_newlines([C | Rest], Acc) = Res :-
    (if char.to_int(C) = 10 then Res = count_newlines(Rest, Acc + 1)
     else Res = count_newlines(Rest, Acc)).

:- func last_char(list(char)) = char.
last_char(Chars) = Res :-
    (if Chars = [C] then Res = C
     else if Chars = [_ | Rest] then Res = last_char(Rest)
     else Res = ' ').

:- func json_set_key(json, string, json) = json.
json_set_key(Value, Key, NewVal) = Res :-
    (if Value = jobj(Fields) then
        Res = jobj(set_key_fields(Fields, Key, NewVal, []))
     else
        Res = Value).

:- func set_key_fields(list(pair(string, json)), string, json, list(pair(string, json))) =
    list(pair(string, json)).
set_key_fields([], _, _, Acc) = list.reverse(Acc).
set_key_fields([K - V | Rest], Key, NewVal, Acc) = Res :-
    (if K = Key then
        Res = set_key_fields(Rest, Key, NewVal, [K - NewVal | Acc])
     else
        Res = set_key_fields(Rest, Key, NewVal, [K - V | Acc])).

:- func json_remove_key(json, string) = json.
json_remove_key(Value, Key) = Res :-
    (if Value = jobj(Fields) then
        Res = jobj(remove_key_fields(Fields, Key, []))
     else
        Res = Value).

:- func remove_key_fields(list(pair(string, json)), string, list(pair(string, json))) =
    list(pair(string, json)).
remove_key_fields([], _, Acc) = list.reverse(Acc).
remove_key_fields([K - V | Rest], Key, Acc) = Res :-
    (if K = Key then
        Res = remove_key_fields(Rest, Key, Acc)
     else
        Res = remove_key_fields(Rest, Key, [K - V | Acc])).

% ---------------------------------------------------------------------------
% Tool end event and subagents

:- func tool_end_event(string, int, tool_result) = json.
tool_end_event(Id, Ms, Tool) = Body :-
    Tool = tool_result(_, Error, Content, Used),
    ContentJson = (if parse_json_text(Content) = yes(V) then V else jnull),
    ExitCode = (if json_lookup(ContentJson, "exit_code") = yes(V1),
                    parse_json_i64(V1) = yes(Code) then yes(Code) else no),
    Back = subagents_results_of(ContentJson),
    DefaultEnd = (if Error = yes(E) then plain_error(E)
                  else if ExitCode = yes(CodeEnd) then "exit " ++ int_to_string(CodeEnd)
                  else "ok"),
    End = (if Back = [] ; Error = yes(_) then DefaultEnd else summarize_results(Back)),
    Output0 = (if json_lookup(ContentJson, "output") = yes(jstr(S1)) then S1
               else if json_lookup(ContentJson, "content") = yes(jstr(S2)) then S2
               else ""),
    Output = Output0 ++ concat(map_subagent_texts(Back)),
    CountFileSize = count_key_u64(ContentJson, "file_size"),
    CountBytesRead = count_key_u64(ContentJson, "bytes_read"),
    Unread = imax((if CountFileSize = yes(FS) then
        (if CountBytesRead = yes(BR) then (if FS >= BR then FS - BR else 0) else FS)
        else 0), 1),
    OfSubagents = subagent_omitted_bytes(Back, no),
    Omitted = (if count_key_u64(ContentJson, "omitted_bytes") = yes(N1) then N1
               else if OfSubagents = yes(N2) then N2
               else if json_lookup(ContentJson, "truncated") = yes(jbool(yes)) then Unread
               else 0),
    ExitOk = (if ExitCode = yes(EC) then (if EC = 0 then yes else no) else yes),
    Ok = (if Error = no, ExitOk = yes, all_finished(Back) = yes then yes else no),
    Stopped = (if Error = yes(E2) then stopped_by_user(E2) else no),
    Fields0 = [
        fld("id", jstr(Id)),
        fld("ms", jnum(int_to_string(Ms))),
        fld("ok", jbool(Ok))
    ],
    StoppedFields = (if Stopped = yes then [fld("stopped", jbool(yes))] else []),
    ExitFields = (if ExitCode = yes(EC2) then [fld("exit_code", jnum(int_to_string(EC2)))] else []),
    UsedFields = [fld("used", maybe_used_json(Used))],
    ReturnedJson = map_returned(Back),
    SubFields = (if ReturnedJson = [] then [] else [fld("subagents", jarr(ReturnedJson))]),
    Fields = Fields0 ++ StoppedFields ++ ExitFields ++ UsedFields ++ [
        fld("end", jstr(End)),
        fld("output", jstr(Output)),
        fld("omitted_bytes", jnum(int_to_string(Omitted)))
    ] ++ SubFields,
    Body = ev("tool_end", Fields).

:- func maybe_used_json(maybe(used)) = json.
maybe_used_json(no) = jnull.
maybe_used_json(yes(used(UserUs, SystemUs, Peak))) = jobj(Fields) :-
    PeakFields = (if Peak = yes(P) then [fld("peak_rss_bytes", jnum(int_to_string(P)))] else []),
    Fields = [
        fld("user_us", jnum(int_to_string(UserUs))),
        fld("system_us", jnum(int_to_string(SystemUs)))
    ] ++ PeakFields.

:- func summarize_results(list(subagent_result)) = string.
summarize_results(Back) = join_sep(Entries, ", ") :-
    Counts = count_states(Back, []),
    Entries = map_count_entries(Counts).

:- func count_states(list(subagent_result), list(pair(string, int))) = list(pair(string, int)).
count_states([], Acc) = Acc.
count_states([B | Rest], Acc) = count_states(Rest, bump_state(Acc, B^state)).

:- func bump_state(list(pair(string, int)), string) = list(pair(string, int)).
bump_state([], State) = [pair(State, 1)].
bump_state([K - N | Rest], State) = Res :-
    (if K = State then
        Res = [K - (N + 1) | Rest]
     else
        Res = [K - N | bump_state(Rest, State)]).

:- func map_count_entries(list(pair(string, int))) = list(string).
map_count_entries([]) = [].
map_count_entries([C | Rest]) = [count_entry(C) | map_count_entries(Rest)].

:- func count_entry(pair(string, int)) = string.
count_entry(State - N) = int_to_string(N) ++ " " ++ State.

:- func all_finished(list(subagent_result)) = bool.
all_finished([]) = yes.
all_finished([B | Rest]) = Res :-
    (if B^state = "finished" then Res = all_finished(Rest) else Res = no).

:- func subagent_omitted_bytes(list(subagent_result), maybe(int)) = maybe(int).
subagent_omitted_bytes([], Acc) = Acc.
subagent_omitted_bytes([B | Rest], Acc) = Res :-
    (if B^omitted_bytes = yes(N) then
        Acc1 = (if Acc = yes(A) then yes(A + N) else yes(N))
     else
        Acc1 = Acc),
    Res = subagent_omitted_bytes(Rest, Acc1).

:- func searched_lines(list(string)) = string.
searched_lines([]) = "".
searched_lines([S | Rest]) = "searched " ++ S ++ "\n" ++ searched_lines(Rest).

:- func subagent_result_text(subagent_result) = string.
subagent_result_text(B) = Text :-
    Why = (if B^why = yes(W) then ": " ++ W else ""),
    Words = (if B^answer = yes(A) then A ++ "\n"
             else if B^unfinished = yes(U) then "Incomplete answer:\n" ++ U ++ "\n"
             else ""),
    Searched = searched_lines(B^searched),
    Text = B^name ++ ", " ++ B^state ++ Why ++ "\n" ++ Searched ++ Words.

:- func returned_json(subagent_result) = json.
returned_json(B) = jobj(Fields) :-
    Cited = map_cited(B^sources),
    CitedFields = (if Cited = [] then [] else [fld("cited", jarr(Cited))]),
    Fields = subagent_result_fields(B) ++ CitedFields.

:- func subagent_result_fields(subagent_result) = list(pair(string, json)).
subagent_result_fields(B) = Fields :-
    WhyFields = opt_str_field("why", B^why),
    OmittedFields = opt_int_field("omitted_bytes", B^omitted_bytes),
    OutsideFields = (if B^outside = yes then [fld("outside", jbool(yes))] else []),
    SourcesFields = (if B^sources = [] then [] else [fld("sources", jarr(map_json_strings(B^sources)))]),
    SearchedFields = (if B^searched = [] then [] else [fld("searched", jarr(map_json_strings(B^searched)))]),
    SearchesFields = (if B^searches = 0 then [] else [fld("searches", jnum(int_to_string(B^searches)))]),
    RoleFields = opt_str_field("role", B^role),
    ModelFields = [fld("model", jstr(B^model))],
    EffortFields = opt_str_field("effort", B^effort),
    RequestsFields = [fld("requests", jnum(int_to_string(B^requests)))],
    CostFields = [fld("cost", jstr(B^cost))],
    DurationFields = opt_int_field("duration_ms", B^duration_ms),
    Fields = [fld("name", jstr(B^name)), fld("state", jstr(B^state))] ++
        WhyFields ++ OmittedFields ++
        OutsideFields ++ SourcesFields ++ SearchedFields ++ SearchesFields ++
        RoleFields ++ ModelFields ++ EffortFields ++ RequestsFields ++
        CostFields ++ DurationFields.

:- func opt_str_field(string, maybe(string)) = list(pair(string, json)).
opt_str_field(_, no) = [].
opt_str_field(Key, yes(S)) = [fld(Key, jstr(S))].

:- func opt_int_field(string, maybe(int)) = list(pair(string, json)).
opt_int_field(_, no) = [].
opt_int_field(Key, yes(N)) = [fld(Key, jnum(int_to_string(N)))].

:- func cited_json_from_line(string) = json.
cited_json_from_line(Line) = jobj(Fields) :-
    (if string.sub_string_search(Line, " is ", At) then
        File = take_string(At, Line),
        Rest = drop_string(At + 4, Line),
        (if string.remove_suffix(File, ".txt", _) then
            (if string.sub_string_search(Rest, ", read ", At2) then
                Address = take_string(At2, Rest),
                AddressFields = (if Address = "" then [] else [fld("address", jstr(Address))])
             else
                AddressFields = []),
            Fields = [fld("file", jstr(File))] ++ AddressFields
         else
            Fields = [fld("wrong", jstr(Line))])
     else
        Fields = [fld("wrong", jstr(Line))]).

% ---------------------------------------------------------------------------
% Subagent argument and result parsing

:- type assignment
    --->    assignment(
                name :: string,
                task :: string,
                role :: maybe(string),
                model :: maybe(string),
                effort :: maybe(string),
                give :: list(string),
                changes :: bool,
                web :: maybe(bool),
                search :: maybe(bool)
            ).

:- func assignment_json(assignment) = json.
assignment_json(assignment(Name, Task, Role, Model, Effort, Give, Changes, Web, Search)) =
    jobj(Fields) :-
    RoleFields = opt_str_field("role", Role),
    ModelFields = opt_str_field("model", Model),
    EffortFields = opt_str_field("effort", Effort),
    GiveFields = (if Give = [] then [] else [fld("give", jarr(map_json_strings(Give)))]),
    ChangesFields = (if Changes = yes then [fld("changes", jbool(yes))] else []),
    WebFields = opt_bool_field("web", Web),
    SearchFields = opt_bool_field("search", Search),
    Fields = [fld("name", jstr(Name)), fld("task", jstr(Task))] ++
        RoleFields ++ ModelFields ++ EffortFields ++ GiveFields ++
        ChangesFields ++ WebFields ++ SearchFields.

:- func opt_bool_field(string, maybe(bool)) = list(pair(string, json)).
opt_bool_field(_, no) = [].
opt_bool_field(Key, yes(B)) = [fld(Key, jbool(B))].

:- func subagents_read(string) = list(assignment).
subagents_read(Arguments) = Res :-
    (if parse_json_text(Arguments) = yes(Value),
         json_has_duplicate_keys(Value) = no,
         Value = jobj(Fields),
         args_object_ok(Fields) = yes(Fields1),
         parse_assignments(Fields1) = yes(Res0) then
        Res = Res0
     else
        Res = []).

:- func args_object_ok(list(pair(string, json))) = maybe(list(json)).
args_object_ok(Fields) = Res :-
    (if all_keys_allowed(Fields, ["subagents", "helpers"]) = yes,
         obj_lookup(Fields, "subagents") = yes(V1),
         obj_lookup(Fields, "helpers") = no,
         V1 = jarr(Items) then
        Res = yes(Items)
     else if all_keys_allowed(Fields, ["subagents", "helpers"]) = yes,
         obj_lookup(Fields, "helpers") = yes(V2),
         obj_lookup(Fields, "subagents") = no,
         V2 = jarr(Items) then
        Res = yes(Items)
     else
        Res = no).

:- func all_keys_allowed(list(pair(string, json)), list(string)) = bool.
all_keys_allowed([], _) = yes.
all_keys_allowed([K - _ | Rest], Allowed) = Res :-
    (if list.member(K, Allowed) then Res = all_keys_allowed(Rest, Allowed) else Res = no).

:- func parse_assignments(list(json)) = maybe(list(assignment)).
parse_assignments([]) = yes([]).
parse_assignments([Item | Rest]) = Res :-
    ( parse_assignment(Item) = yes(A) ->
        ( parse_assignments(Rest) = yes(Tail) -> Res = yes([A | Tail])
        ; Res = no)
    ; Res = no).

:- func parse_assignment(json) = maybe(assignment).
parse_assignment(Value) = Res :-
    (if Value = jobj(Fields),
         all_keys_allowed(Fields,
            ["name", "task", "role", "model", "effort", "give", "changes", "web", "search"]) = yes,
         obj_lookup(Fields, "name") = yes(jstr(Name)),
         obj_lookup(Fields, "task") = yes(jstr(Task)),
         opt_str(Fields, "role") = yes(Role),
         opt_str(Fields, "model") = yes(Model),
         opt_str(Fields, "effort") = yes(Effort),
         opt_str_list(Fields, "give") = yes(Give),
         opt_bool(Fields, "changes", no) = yes(Changes),
         opt_maybe_bool(Fields, "web") = yes(Web),
         opt_maybe_bool(Fields, "search") = yes(Search) then
        Res = yes(assignment(Name, Task, Role, Model, Effort, Give, Changes, Web, Search))
     else
        Res = no).

:- func opt_str(list(pair(string, json)), string) = maybe(maybe(string)).
opt_str(Fields, Key) = Res :-
    (if obj_lookup(Fields, Key) = no then Res = yes(no)
     else if obj_lookup(Fields, Key) = yes(jnull) then Res = yes(no)
     else if obj_lookup(Fields, Key) = yes(jstr(S)) then Res = yes(yes(S))
     else Res = no).

:- func opt_str_list(list(pair(string, json)), string) = maybe(list(string)).
opt_str_list(Fields, Key) = Res :-
    (if obj_lookup(Fields, Key) = no then Res = yes([])
     else if obj_lookup(Fields, Key) = yes(jarr(Items)) then
        (if parse_str_list(Items) = yes(L) then Res = yes(L) else Res = no)
     else Res = no).

:- func parse_str_list(list(json)) = maybe(list(string)).
parse_str_list(Items) = Res :-
    (if Items = [] then Res = yes([])
     else if Items = [jstr(S) | Rest] then
        (if parse_str_list(Rest) = yes(Tail) then Res = yes([S | Tail]) else Res = no)
     else Res = no).

:- func opt_bool(list(pair(string, json)), string, bool) = maybe(bool).
opt_bool(Fields, Key, Default) = Res :-
    (if obj_lookup(Fields, Key) = no then Res = yes(Default)
     else if obj_lookup(Fields, Key) = yes(jbool(B)) then Res = yes(B)
     else Res = no).

:- func opt_maybe_bool(list(pair(string, json)), string) = maybe(maybe(bool)).
opt_maybe_bool(Fields, Key) = Res :-
    (if obj_lookup(Fields, Key) = no then Res = yes(no)
     else if obj_lookup(Fields, Key) = yes(jnull) then Res = yes(no)
     else if obj_lookup(Fields, Key) = yes(jbool(B)) then Res = yes(yes(B))
     else Res = no).

:- type subagent_result
    --->    subagent_result(
                name :: string,
                state :: string,
                why :: maybe(string),
                answer :: maybe(string),
                unfinished :: maybe(string),
                omitted_bytes :: maybe(int),
                outside :: bool,
                sources :: list(string),
                searched :: list(string),
                searches :: int,
                role :: maybe(string),
                model :: string,
                effort :: maybe(string),
                requests :: int,
                cost :: string,
                duration_ms :: maybe(int)
            ).

:- func subagents_results_of(json) = list(subagent_result).
subagents_results_of(Content) = Res :-
    (if Content = jobj(_) then
        (if json_lookup(Content, "subagents") = yes(V1) then
            (if V1 = jarr(Items1), parse_subagent_results(Items1) = yes(L1) then Res = L1
             else Res = [])
         else if json_lookup(Content, "helpers") = yes(V2) then
            (if V2 = jarr(Items2), parse_subagent_results(Items2) = yes(L2) then Res = L2
             else Res = [])
         else
            Res = [])
     else
        Res = []).

:- func parse_subagent_results(list(json)) = maybe(list(subagent_result)).
parse_subagent_results([]) = yes([]).
parse_subagent_results([Item | Rest]) = Res :-
    ( parse_subagent_result(Item) = yes(B) ->
        ( parse_subagent_results(Rest) = yes(Tail) -> Res = yes([B | Tail])
        ; Res = no)
    ; Res = no).

:- func parse_subagent_result(json) = maybe(subagent_result).
parse_subagent_result(Value) = Res :-
    (if Value = jobj(Fields),
         obj_lookup(Fields, "name") = yes(jstr(Name)),
         obj_lookup(Fields, "state") = yes(jstr(State)),
         opt_str(Fields, "why") = yes(Why),
         opt_str(Fields, "answer") = yes(Answer),
         opt_str(Fields, "unfinished") = yes(Unfinished),
         opt_int(Fields, "omitted_bytes") = yes(Omitted),
         opt_bool(Fields, "outside", no) = yes(Outside),
         opt_str_list(Fields, "sources") = yes(Sources),
         opt_str_list(Fields, "searched") = yes(Searched),
         opt_int_default(Fields, "searches", 0) = yes(Searches),
         opt_str(Fields, "role") = yes(Role),
         opt_str_default(Fields, "model", "") = yes(Model),
         opt_str(Fields, "effort") = yes(Effort),
         opt_int_default(Fields, "requests", 0) = yes(Requests),
         opt_str_default(Fields, "cost", "") = yes(Cost),
         opt_int(Fields, "duration_ms") = yes(Duration) then
        Res = yes(subagent_result(Name, State, Why, Answer, Unfinished, Omitted,
            Outside, Sources, Searched, Searches, Role, Model, Effort, Requests,
            Cost, Duration))
     else
        Res = no).

:- func opt_int(list(pair(string, json)), string) = maybe(maybe(int)).
opt_int(Fields, Key) = Res :-
    (if obj_lookup(Fields, Key) = no then Res = yes(no)
     else if obj_lookup(Fields, Key) = yes(jnull) then Res = yes(no)
     else if obj_lookup(Fields, Key) = yes(V), parse_json_u64(V) = yes(N) then
        Res = yes(yes(N))
     else Res = no).

:- func opt_int_default(list(pair(string, json)), string, int) = maybe(int).
opt_int_default(Fields, Key, Default) = Res :-
    (if obj_lookup(Fields, Key) = no then Res = yes(Default)
     else if obj_lookup(Fields, Key) = yes(V), parse_json_u64(V) = yes(N) then
        Res = yes(N)
     else Res = no).

:- func opt_str_default(list(pair(string, json)), string, string) = maybe(string).
opt_str_default(Fields, Key, Default) = Res :-
    (if obj_lookup(Fields, Key) = no then Res = yes(Default)
     else if obj_lookup(Fields, Key) = yes(jstr(S)) then Res = yes(S)
     else Res = no).

% ---------------------------------------------------------------------------
% JSON helpers

:- func json_has_duplicate_keys(json) = bool.
json_has_duplicate_keys(Value) = Res :-
    (if Value = jobj(Fields) then
        (if keys_unique(Fields, []) = yes then Res = any_duplicate_values(Fields)
         else Res = yes)
     else if Value = jarr(Items) then
        Res = any_duplicate_items(Items)
     else
        Res = no).

:- func keys_unique(list(pair(string, json)), list(string)) = bool.
keys_unique([], _) = yes.
keys_unique([K - _ | Rest], Seen) = Res :-
    (if list.member(K, Seen) then Res = no else Res = keys_unique(Rest, [K | Seen])).

:- func any_duplicate_values(list(pair(string, json))) = bool.
any_duplicate_values([]) = no.
any_duplicate_values([_ - V | Rest]) = Res :-
    (if json_has_duplicate_keys(V) = yes then Res = yes else Res = any_duplicate_values(Rest)).

:- func any_duplicate_items(list(json)) = bool.
any_duplicate_items([]) = no.
any_duplicate_items([V | Rest]) = Res :-
    (if json_has_duplicate_keys(V) = yes then Res = yes else Res = any_duplicate_items(Rest)).

:- func maybe_str_json(maybe(string)) = json.
maybe_str_json(no) = jnull.
maybe_str_json(yes(S)) = jstr(S).

:- func maybe_int_json(maybe(int)) = json.
maybe_int_json(no) = jnull.
maybe_int_json(yes(N)) = jnum(int_to_string(N)).

:- func maybe_speaker_json(maybe(speaker)) = json.
maybe_speaker_json(no) = jnull.
maybe_speaker_json(yes(speaker_owner)) = jstr("owner").
maybe_speaker_json(yes(speaker_piped)) = jstr("piped").
maybe_speaker_json(yes(speaker_lead)) = jstr("lead").

:- func maybe_fork_json(maybe(fork_origin)) = json.
maybe_fork_json(no) = jnull.
maybe_fork_json(yes(fork_origin(Thread, Records, NotCopied))) = jobj(Fields) :-
    NotFields = (if NotCopied = yes(Spend) then [fld("not_copied", spend_json(Spend))] else []),
    Fields = [fld("thread", jstr(Thread)), fld("records", jnum(int_to_string(Records)))] ++ NotFields.

:- func spend_json(spend) = json.
spend_json(spend(Settled, Unknown, UnderWay, Searches, Searched, Largest)) = jobj([
    fld("settled", pico_json(Settled)),
    fld("unknown", jnum(int_to_string(Unknown))),
    fld("under_way", jnum(int_to_string(UnderWay))),
    fld("searches", jnum(int_to_string(Searches))),
    fld("searched", pico_json(Searched)),
    fld("largest", pico_json(Largest))
]).

:- func picture_brief(picture) = json.
picture_brief(Picture) = jobj([
    fld("bytes", jnum(int_to_string(picture_bytes(Picture)))),
    fld("name", jstr(Name))
]) :-
    Picture = picture(Name, _, _).

:- func pairs_json(list(pair(string, string))) = json.
pairs_json(Pairs) = jarr(map_pairs_json(Pairs)).

:- func map_pairs_json(list(pair(string, string))) = list(json).
map_pairs_json([]) = [].
map_pairs_json([P | Rest]) = [pair_json(P) | map_pairs_json(Rest)].

:- func pair_json(pair(string, string)) = json.
pair_json(A - B) = jarr([jstr(A), jstr(B)]).

:- func change_json(change) = json.
change_json(change(Path, Before, After, Added, Removed, Patch)) = jobj([
    fld("path", jstr(Path)),
    fld("how", jstr(How)),
    fld("added", jnum(int_to_string(Added))),
    fld("removed", jnum(int_to_string(Removed))),
    fld("patch", jstr(Patch))
]) :-
    How = (if Before = no then "new" else if After = no then "gone" else "changed").

:- func terms_event(terms) = json.
terms_event(Terms) = Body :-
    Terms = terms(Folder, _, _, Reads, Writes, Web, Search, Delegation, _,
        _, _, _, ViewNotice, Route),
    Route = route(_, BaseUrl, Model, Billing, _, Effort, EffortPinned, Tier, _, _, _, _),
    WebFields = (if Web = yes then [fld("web", jbool(yes))] else []),
    SearchFields = (if Search = yes(Service) then
        [fld("search", jstr(search_service_recipient(Service)))] else []),
    DelegationFields = (if Delegation = yes(D) then
        [fld("delegation", jstr(delegation_string(D)))] else []),
    ViewFields = (if ViewNotice = yes(V) then [fld("view_notice", jstr(V))] else []),
    Fields = [
        fld("folder", jstr(Folder)),
        fld("reads", jarr(map_json_strings(Reads))),
        fld("writes", jarr(map_json_strings(Writes)))
    ] ++ WebFields ++ SearchFields ++ DelegationFields ++ [
        fld("route", jstr(route_name(Route))),
        fld("model", jstr(Model)),
        fld("base_url", jstr(BaseUrl)),
        fld("provider", jstr(route_provider(Route))),
        fld("effort", maybe_str_json(Effort)),
        fld("effort_pinned", jbool(EffortPinned)),
        fld("tier", maybe_str_json(Tier)),
        fld("payer", jstr(payer_string(Billing))),
        fld("brief", jstr(route_brief(Route)))
    ] ++ ViewFields,
    Body = ev("terms", Fields).

:- func route_name(route) = string.
route_name(route(Name, _, _, _, _, _, _, _, _, _, _, _)) = Name.

:- func delegation_string(delegation_style) = string.
delegation_string(delegation_manual) = "manual".
delegation_string(delegation_selective) = "selective".
delegation_string(delegation_balanced) = "balanced".
delegation_string(delegation_aggressive) = "aggressive".

:- func ask_kind_string(ask_kind) = string.
ask_kind_string(ask_choice) = "choice".
ask_kind_string(ask_permission) = "permission".

:- func cost_of_billing(billing_outcome) = cost.
cost_of_billing(bo_settled(Picos)) = cost_settled(Picos).
cost_of_billing(bo_verified_zero(_)) = cost_zero.
cost_of_billing(bo_not_metered) = cost_not_metered.
cost_of_billing(bo_unknown(_, _)) = cost_unknown.

:- func cost_json(cost) = json.
cost_json(cost_settled(Picos)) = jobj([fld("kind", jstr("settled")),
    fld("picos", pico_json(Picos))]).
cost_json(cost_zero) = jobj([fld("kind", jstr("zero"))]).
cost_json(cost_not_metered) = jobj([fld("kind", jstr("not_metered"))]).
cost_json(cost_unknown) = jobj([fld("kind", jstr("unknown"))]).

:- func maybe_cost_json(maybe(cost)) = json.
maybe_cost_json(no) = jnull.
maybe_cost_json(yes(C)) = cost_json(C).

:- func parse_json_u64(json) = maybe(int).
parse_json_u64(Value) = Res :-
    (if Value = jnum(Raw), valid_digits_raw(Raw) = yes,
         string.to_int(Raw, N), N >= 0 then Res = yes(N)
     else Res = no).

:- func parse_json_i64(json) = maybe(int).
parse_json_i64(Value) = Res :-
    (if Value = jnum(Raw), valid_signed_raw(Raw) = yes,
         string.to_int(Raw, N) then Res = yes(N)
     else Res = no).

:- func valid_digits_raw(string) = bool.
valid_digits_raw(S) = valid_digits_chars(string.to_char_list(S)).

:- func valid_digits_chars(list(char)) = bool.
valid_digits_chars([]) = no.
valid_digits_chars([C | Rest]) = Res :-
    N = char.to_int(C),
    (if N >= 48, N =< 57 then Res = valid_digits_rest(Rest) else Res = no).

:- func valid_digits_rest(list(char)) = bool.
valid_digits_rest([]) = yes.
valid_digits_rest([C | Rest]) = Res :-
    N = char.to_int(C),
    (if N >= 48, N =< 57 then Res = valid_digits_rest(Rest) else Res = no).

:- func valid_signed_raw(string) = bool.
valid_signed_raw(S) = Res :-
    Chars = string.to_char_list(S),
    (if Chars = [C | Rest], char.to_int(C) = 45 then
        Res = valid_digits_chars(Rest)
     else
        Res = valid_digits_raw(S)).

:- func count_key_u64(json, string) = maybe(int).
count_key_u64(Content, Key) = Res :-
    (if json_lookup(Content, Key) = yes(V), parse_json_u64(V) = yes(N) then
        Res = yes(N)
     else
        Res = no).

:- func requested_queries(string) = maybe(string).
requested_queries(Arguments) = Res :-
    (if parse_json_text(Arguments) = yes(Value),
         Value = jobj(Fields),
         all_keys_allowed(Fields, ["queries", "goal"]) = yes,
         obj_lookup(Fields, "queries") = yes(jarr(Items)),
         parse_str_list(Items) = yes(Queries),
         goal_ok(Fields) = yes then
        Joined = join_sep(Queries, " · "),
        (if Joined = "" then Res = no else Res = yes(Joined))
     else
        Res = no).

:- func goal_ok(list(pair(string, json))) = bool.
goal_ok(Fields) = Res :-
    (if obj_lookup(Fields, "goal") = no then Res = yes
     else if obj_lookup(Fields, "goal") = yes(jnull) then Res = yes
     else if obj_lookup(Fields, "goal") = yes(jstr(_)) then Res = yes
     else Res = no).

:- func starts_with(string, string) = bool.
starts_with(S, Prefix) = Res :-
    (if string.remove_prefix(Prefix, S, _) then Res = yes else Res = no).

:- func take_string(int, string) = string.
take_string(N, S) = string.from_char_list(take_chars_list(N, string.to_char_list(S))).

:- func drop_string(int, string) = string.
drop_string(N, S) = string.from_char_list(drop_chars_list(N, string.to_char_list(S))).

:- func take_chars_list(int, list(char)) = list(char).
take_chars_list(N, Chars) = Res :-
    (if N =< 0 then Res = []
     else if Chars = [C | Rest] then Res = [C | take_chars_list(N - 1, Rest)]
     else Res = []).

:- func drop_chars_list(int, list(char)) = list(char).
drop_chars_list(N, Chars) = Res :-
    (if N =< 0 then Res = Chars
     else if Chars = [_ | Rest] then Res = drop_chars_list(N - 1, Rest)
     else Res = []).

:- func join_sep(list(string), string) = string.
join_sep(Items, Sep) = Res :-
    (if Items = [] then Res = ""
     else if Items = [S] then Res = S
     else if Items = [S | Rest] then Res = S ++ Sep ++ join_sep(Rest, Sep)
     else Res = "").

:- func join_commas(list(string)) = string.
join_commas(Items) = join_sep(Items, ", ").

:- func concat(list(string)) = string.
concat(Items) = string.append_list(Items).

:- func map_json_strings(list(string)) = list(json).
map_json_strings([]) = [].
map_json_strings([S | Rest]) = [jstr(S) | map_json_strings(Rest)].

:- func map_pictures(list(picture)) = list(json).
map_pictures([]) = [].
map_pictures([P | Rest]) = [picture_brief(P) | map_pictures(Rest)].

:- func map_open_lost(list(open_entry)) = list(json).
map_open_lost([]) = [].
map_open_lost([E | Rest]) = [open_to_lost(E) | map_open_lost(Rest)].

:- func map_changes(list(change)) = list(json).
map_changes([]) = [].
map_changes([C | Rest]) = [change_json(C) | map_changes(Rest)].

:- func map_assignments(list(assignment)) = list(json).
map_assignments([]) = [].
map_assignments([A | Rest]) = [assignment_json(A) | map_assignments(Rest)].

:- func map_cited(list(string)) = list(json).
map_cited([]) = [].
map_cited([S | Rest]) = [cited_json_from_line(S) | map_cited(Rest)].

:- func map_returned(list(subagent_result)) = list(json).
map_returned([]) = [].
map_returned([B | Rest]) = [returned_json(B) | map_returned(Rest)].

:- func map_subagent_texts(list(subagent_result)) = list(string).
map_subagent_texts([]) = [].
map_subagent_texts([B | Rest]) = [subagent_result_text(B) | map_subagent_texts(Rest)].

:- func map_assignment_names(list(assignment)) = list(string).
map_assignment_names([]) = [].
map_assignment_names([A | Rest]) = [A^name | map_assignment_names(Rest)].

:- func map_wrap_rest(string, list(json)) = list(json).
map_wrap_rest(_, []) = [].
map_wrap_rest(Thread, [B | Rest]) = [wrap_rest(Thread, B) | map_wrap_rest(Thread, Rest)].

:- func map_wrap_event(string, int, maybe(int), list(json)) = list(json).
map_wrap_event(_, _, _, []) = [].
map_wrap_event(Thread, Seq, At, [B | Rest]) =
    [wrap_event(Thread, Seq, At, B) | map_wrap_event(Thread, Seq, At, Rest)].
