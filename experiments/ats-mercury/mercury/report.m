% Cost, context and historical-request reports built from replayed journals.

:- module report.

:- interface.

:- import_module list.
:- import_module maybe.
:- import_module replay.

% Cost report matching `skein cost -j` for the supplied replayed threads.
:- func cost_json(list(replay_state)) = maybe_error(string).

% Context usage of one thread matching context_usage::of_thread plus the
% shared Context display helpers.
:- func context_json(replay_state) = maybe_error(string).

% Rebuild the Chat Completions body for the model intent at 0-based record
% index Index.
:- func request_body(replay_state, int) = maybe_error(string).

% Find the 0-based record index of the Nth (1-based) model intent.
:- func model_intent_index(replay_state, int) = maybe_error(int).

:- implementation.

:- import_module accounting.
:- import_module bool.
:- import_module char.
:- import_module context.
:- import_module int.
:- import_module ipc.
:- import_module money.
:- import_module pair.
:- import_module records.
:- import_module request.
:- import_module string.

% ---------------------------------------------------------------------------
% Small helpers

:- func count_utf8(string) = int.
count_utf8(S) = string.count_utf8_code_units(S).

:- func bool_json(bool) = json.
bool_json(yes) = jbool(yes).
bool_json(no) = jbool(no).

:- func maybe_string_json(maybe(string)) = json.
maybe_string_json(no) = jnull.
maybe_string_json(yes(S)) = jstr(S).

:- func maybe_int_json(maybe(int)) = json.
maybe_int_json(no) = jnull.
maybe_int_json(yes(N)) = jnum(string.int_to_string(N)).

:- func maybe_pico_json(maybe(pico_usd)) = json.
maybe_pico_json(no) = jnull.
maybe_pico_json(yes(P)) = jstr(display_pico(P)).

% ---------------------------------------------------------------------------
% Request body

request_body(State, Index) = reconstruct_chat_request(State, Index).

model_intent_index(State, Nth) = Res :-
    Records = state_records(State),
    Indexed = zip_index(Records, 0),
    Res = find_nth_model_intent(Indexed, Nth).

:- func zip_index(list(T), int) = list(pair(int, T)).
zip_index([], _) = [].
zip_index([X | Rest], I) = [I - X | zip_index(Rest, I + 1)].

:- func find_nth_model_intent(list(pair(int, record)), int) = maybe_error(int).
find_nth_model_intent(Entries, Nth) = Res :-
    (if Nth < 1 then
        Res = error("intent number must be 1 or greater")
     else
        Res = find_nth_model_intent_acc(Entries, Nth, 0)
    ).

:- func find_nth_model_intent_acc(list(pair(int, record)), int, int) = maybe_error(int).
find_nth_model_intent_acc([], _, _) = error("no model intent with that number").
find_nth_model_intent_acc([I - R | Rest], Nth, Seen) = Res :-
    (if R = rec_intent(intent_rec(_, eff_model(_))) then
        (if Seen + 1 = Nth then Res = ok(I)
         else Res = find_nth_model_intent_acc(Rest, Nth, Seen + 1))
     else
        Res = find_nth_model_intent_acc(Rest, Nth, Seen)
    ).

% ---------------------------------------------------------------------------
% Cost report

:- type open_model
    --->    open_model(string, model_request, string, bool).

:- type open_search
    --->    open_search(string, call).

:- type call_acc
    --->    call_acc(list(open_model), list(open_search), list(pair(string, maybe(call))),
                maybe(speaker)).

:- func calls_of_state(replay_state) = list(pair(string, maybe(call))).
calls_of_state(State) = Res :-
    Records = state_records(State),
    Times = state_times(State),
    Acc0 = call_acc([], [], [], no),
    Acc = collect_calls(Records, Times, no, Acc0),
    Acc = call_acc(OpenModels, OpenSearches, Calls, _),
    OpenModelCalls = list.map(open_model_call, OpenModels),
    OpenSearchCalls = list.map(open_search_call, OpenSearches),
    Res = list.reverse(Calls) ++ OpenModelCalls ++ OpenSearchCalls.

:- func collect_calls(list(record), list(maybe(int)), maybe(speaker), call_acc) = call_acc.
collect_calls([], _, _, Acc) = Acc.
collect_calls([R | Rest], Times, Speaker, Acc0) = Acc :-
    At = head_time(Times),
    RestTimes = tail_time(Times),
    Acc1 = step_call(R, At, Speaker, Acc0),
    Speaker1 = (if R = rec_say(say_rec(_, By, _, _, _, _, _, _)) then By else Speaker),
    Acc = collect_calls(Rest, RestTimes, Speaker1, Acc1).

:- func head_time(list(maybe(int))) = maybe(int).
head_time([T | _]) = T.
head_time([]) = no.

:- func tail_time(list(maybe(int))) = list(maybe(int)).
tail_time([_ | Rest]) = Rest.
tail_time([]) = [].

:- func step_call(record, maybe(int), maybe(speaker), call_acc) = call_acc.
step_call(R, At, Speaker, Acc) = Res :-
    Acc = call_acc(OpenModels, OpenSearches, Calls, _),
    (if R = rec_intent(intent_rec(Id, eff_model(MReq))) then
        Day = day_of(At),
        BySub = (if Speaker = yes(speaker_lead) then yes else no),
        Res = call_acc([open_model(Id, MReq, Day, BySub) | OpenModels], OpenSearches, Calls, Speaker)
     else if R = rec_receipt(receipt_rec(Id, DurationMs, out_model(Reply))) then
        (if remove_open_model(OpenModels, Id) = yes(Found - OpenRest) then
            Found = open_model(_FoundId, MReq, Day, BySub),
            Reply = model_reply(Status, _, _, _, _, _, _, PromptTokens, CachedTokens,
                _, CompletionTokens, _, Billing, _, _, _, _, _, _, _),
            Sent = (if Status = reply_not_sent then no else yes),
            Usage = usage(PromptTokens, CachedTokens, CompletionTokens, DurationMs),
            BillingOut = convert_reply_billing(Billing),
            Call = call_of_request(MReq, Day, BillingOut, yes(Usage), BySub),
            (if Sent = yes then Entry = yes(Call) else Entry = no),
            Res = call_acc(OpenRest, OpenSearches, [Id - Entry | Calls], Speaker)
         else
            Res = Acc
        )
     else if R = rec_intent(intent_rec(Id, eff_search(Sent))) then
        Sent = search_sent(By, Url, _Body, _PriceUsd),
        Host = host_of_url(Url),
        Through = single_line(By ++ " at " ++ Host),
        Day = day_of(At),
        BySub = (if Speaker = yes(speaker_lead) then yes else no),
        SearchCall = call(Day, "web search", Through, no, no, no, yes(BySub), yes),
        Res = call_acc(OpenModels, [open_search(Id, SearchCall) | OpenSearches], Calls, Speaker)
     else if R = rec_receipt(receipt_rec(Id, _, out_search(Ended))) then
        (if remove_open_search(OpenSearches, Id) = yes(Found - OpenRest) then
            Found = open_search(_FoundId, SearchCall),
            SearchCall = call(Day, Model, Through, _, OnPlan, Usage, BySub, IsSearch),
            Ended = search_ended(Sent, _, _, _, _),
            Billing = yes(money.unknown("the service reports no price", no)),
            Updated = call(Day, Model, Through, Billing, OnPlan, Usage, BySub, IsSearch),
            (if Sent = yes then Entry = yes(Updated) else Entry = no),
            Res = call_acc(OpenModels, OpenRest, [Id - Entry | Calls], Speaker)
         else
            Res = Acc
        )
     else
        Res = Acc
    ).

:- func remove_open_model(list(open_model), string) = maybe(pair(open_model, list(open_model))).
remove_open_model([], _) = no.
remove_open_model([O | Rest], Id) = Res :-
    O = open_model(OpenId, _, _, _),
    (if OpenId = Id then Res = yes(O - Rest)
     else if remove_open_model(Rest, Id) = yes(Found - Rest2) then Res = yes(Found - [O | Rest2])
     else Res = no).

:- func remove_open_search(list(open_search), string) = maybe(pair(open_search, list(open_search))).
remove_open_search([], _) = no.
remove_open_search([O | Rest], Id) = Res :-
    O = open_search(OpenId, _),
    (if OpenId = Id then Res = yes(O - Rest)
     else if remove_open_search(Rest, Id) = yes(Found - Rest2) then Res = yes(Found - [O | Rest2])
     else Res = no).

:- func open_model_call(open_model) = pair(string, maybe(call)).
open_model_call(open_model(Id, MReq, Day, BySub)) =
    Id - yes(call_of_request(MReq, Day, no, no, BySub)).

:- func open_search_call(open_search) = pair(string, maybe(call)).
open_search_call(open_search(Id, Call)) = Id - yes(Call).

:- func call_of_request(model_request, string, maybe(money.billing_outcome),
    maybe(usage), bool) = call.
call_of_request(MReq, Day, Billing, UsageOpt, BySub) = Call :-
    MReq = model_request(Api, BaseUrl, _ReqBilling, _System, Params, _Sha, _Price, _Reserved),
    ModelRaw = (if json_lookup(Params, "model") = yes(jstr(M)) then M else "unknown model"),
    Model = single_line(ModelRaw),
    Host = host_of_url(BaseUrl),
    Named = provider_only(Params),
    Through = through_text(Api, BaseUrl, Host, Named),
    OnPlan = (if Api = api_chat then no else yes),
    Call = call(Day, Model, Through, Billing, OnPlan, UsageOpt, yes(BySub), no).

:- func provider_only(json) = list(string).
provider_only(Params) = Res :-
    (if json_lookup(Params, "provider") = yes(jobj(PFields)),
         obj_lookup(PFields, "only") = yes(jarr(Items)) then
        Res = strings_of(Items)
     else
        Res = []
    ).

:- func strings_of(list(json)) = list(string).
strings_of(Items) = Res :-
    (if Items = [jstr(S) | Rest] then
        Res = [S | strings_of(Rest)]
     else if Items = [_ | Rest] then
        Res = strings_of(Rest)
     else
        Res = []
    ).

:- func through_text(api, string, string, list(string)) = string.
through_text(Api, BaseUrl, Host, Named) = Res :-
    (if Api = api_responses then
        Res = "ChatGPT plan"
     else if Api = api_claude_code then
        Res = "Claude plan"
     else if is_loopback_base_url(BaseUrl) = yes then
        Res = "this computer"
     else if Named = [] then
        Res = single_line(Host)
     else
        Res = single_line(string.join_list(", ", Named) ++ " at " ++ Host)
    ).

:- func host_of_url(string) = string.
host_of_url(Url) = Res :-
    Parts = string.split_at_char('/', Url),
    (if list.index0(Parts, 2, Host) then Res = Host else Res = Url).

:- func is_loopback_base_url(string) = bool.
is_loopback_base_url(Url) = Res :-
    (if string.remove_prefix("http://", Url, Rest) then
        Res = is_loopback_authority(authority_of(Rest))
     else if string.remove_prefix("https://", Url, Rest2) then
        Res = is_loopback_authority(authority_of(Rest2))
     else
        Res = no
    ).

:- func authority_of(string) = string.
authority_of(S) = string.from_char_list(authority_chars(string.to_char_list(S))).

:- func authority_chars(list(char)) = list(char).
authority_chars([]) = [].
authority_chars([C | Rest]) = Res :-
    N = char.to_int(C),
    (if N = 47 ; N = 63 ; N = 35 then Res = []
     else Res = [C | authority_chars(Rest)]).

:- func is_loopback_authority(string) = bool.
is_loopback_authority(Authority) = Res :-
    (if Authority = "" then Res = no
     else if string.sub_string_search(Authority, "@", _) then Res = no
     else if string.prefix(Authority, "[") then
        Res = bracket_loopback(Authority)
     else
        Parts = string.split_at_char(':', Authority),
        (if Parts = [Host] then Res = loopback_host(Host)
         else if Parts = [Host, Port] then
            (if valid_port(Port) = yes then Res = loopback_host(Host) else Res = no)
         else Res = no)
    ).

:- func bracket_loopback(string) = bool.
bracket_loopback(Authority) = Res :-
    (if string.remove_prefix("[", Authority, R1),
         string.sub_string_search(R1, "]", Pos),
         string.between(R1, 0, Pos) = "::1" then
        Tail = string.between(R1, Pos + 1, string.length(R1)),
        (if Tail = "" then Res = yes
         else if string.remove_prefix(":", Tail, Port) then Res = valid_port(Port)
         else Res = no)
     else
        Res = no
    ).

:- func loopback_host(string) = bool.
loopback_host(Host) = Res :-
    (if Host = "127.0.0.1" then Res = yes
     else if string.to_lower(Host) = "localhost" then Res = yes
     else Res = no).

:- func valid_port(string) = bool.
valid_port(Port) = Res :-
    (if Port = "" then Res = no else Res = all_digits(string.to_char_list(Port))).

:- func all_digits(list(char)) = bool.
all_digits([]) = no.
all_digits([C | Rest]) = Res :-
    N = char.to_int(C),
    (if N >= 48, N =< 57 then
        (if Rest = [] then Res = yes else Res = all_digits_rest(Rest))
     else Res = no).

:- func all_digits_rest(list(char)) = bool.
all_digits_rest([]) = yes.
all_digits_rest([C | Rest]) = Res :-
    N = char.to_int(C),
    (if N >= 48, N =< 57 then Res = all_digits_rest(Rest) else Res = no).

:- func single_line(string) = string.
single_line(S) = Res :-
    Sanitized = sanitize_text(S),
    Words = string.words(Sanitized),
    Joined = string.join_list(" ", Words),
    Chars = string.to_char_list(Joined),
    Taken = take_chars(2000, Chars),
    Res = string.from_char_list(Taken).

:- func sanitize_text(string) = string.
sanitize_text(S) = string.from_char_list(list.map(sanitize_char, string.to_char_list(S))).

:- func sanitize_char(char) = char.
sanitize_char(C) = Res :-
    N = char.to_int(C),
    (if N = 10 ; N = 9 then
        Res = C
     else if N < 32 ; N = 127 then
        Res = char.det_from_int(65533)
     else if is_bidi_control(N) = yes then
        Res = char.det_from_int(65533)
     else
        Res = C
    ).

:- func is_bidi_control(int) = bool.
is_bidi_control(N) = Res :-
    (if N = 1564 ; N = 8232 ; N = 8233 ; N = 8206 ; N = 8207 then Res = yes
     else if N >= 8234, N =< 8238 then Res = yes
     else if N >= 8294, N =< 8297 then Res = yes
     else Res = no).

:- func take_chars(int, list(char)) = list(char).
take_chars(N, Chars) = Res :-
    (if N =< 0 then Res = []
     else if Chars = [C | Rest] then Res = [C | take_chars(N - 1, Rest)]
     else Res = []).

:- func day_of(maybe(int)) = string.
day_of(no) = "undated".
day_of(yes(At)) = format_date(At).

% UTC date (YYYY-MM-DD) for a Unix millisecond timestamp. The Rust reference
% uses localtime; test fixtures choose times whose local and UTC dates agree.
:- func format_date(int) = string.
format_date(AtMs) = Res :-
    Days = floor_div(AtMs / 1000, 86400),
    civil_from_days(Days) = Y - (M - D),
    Res = pad4(Y) ++ "-" ++ pad2(M) ++ "-" ++ pad2(D).

:- func floor_div(int, int) = int.
floor_div(A, B) = Res :-
    (if A >= 0 then Res = A / B
     else Res = -(((-A) + B - 1) / B)).

:- func civil_from_days(int) = pair(int, pair(int, int)).
civil_from_days(Z0) = Y - (M - D) :-
    Z = Z0 + 719468,
    Era = (if Z >= 0 then Z / 146097 else (Z - 146096) / 146097),
    Doe = Z - Era * 146097,
    Yoe = (Doe - Doe / 1460 + Doe / 36524 - Doe / 146096) / 365,
    Y0 = Yoe + Era * 400,
    Doy = Doe - (365 * Yoe + Yoe / 4 - Yoe / 100),
    Mp = (5 * Doy + 2) / 153,
    D = Doy - (153 * Mp + 2) / 5 + 1,
    M = (if Mp < 10 then Mp + 3 else Mp - 9),
    Y = Y0 + (if M =< 2 then 1 else 0).

:- func pad4(int) = string.
pad4(N) = string.pad_left(string.int_to_string(N), '0', 4).

:- func pad2(int) = string.
pad2(N) = string.pad_left(string.int_to_string(N), '0', 2).

:- func convert_billing(records.billing_outcome) = maybe_error(money.billing_outcome).
convert_billing(B) = Res :-
    (if B = bo_settled(Picos) then
        (if money.from_picos(Picos) = ok(P) then Res = ok(money.settled(P))
         else if money.from_picos(Picos) = error(E) then Res = error(E)
         else Res = error("bad picos"))
     else if B = bo_verified_zero(Reason) then
        Res = ok(money.verified_zero(Reason))
     else if B = bo_not_metered then
        Res = ok(money.not_metered)
     else if B = bo_unknown(Reason, Reported) then
        (if Reported = no then Res = ok(money.unknown(Reason, no))
         else if Reported = yes(Picos) then
            (if money.from_picos(Picos) = ok(P) then Res = ok(money.unknown(Reason, yes(P)))
             else if money.from_picos(Picos) = error(E) then Res = error(E)
             else Res = error("bad reported picos"))
         else Res = error("bad reported picos"))
     else
        Res = error("bad billing outcome")).

:- func convert_reply_billing(records.billing_outcome) = maybe(money.billing_outcome).
convert_reply_billing(B) = Res :-
    (if convert_billing(B) = ok(MB) then Res = yes(MB) else Res = no).

:- type row_key
    --->    row_key(string, string, string).

:- type row
    --->    row(row_key, sum).

cost_json(States) = Res :-
    Entries = list.condense(list.map(calls_of_state, States)),
    Dedup = accounting.dedup_calls(Entries),
    Calls = extract_calls(Dedup),
    RowResult = build_rows(Calls, []),
    (if RowResult = ok(Rows) then
        (if build_total(Calls, sum_empty) = ok(Total) then
            RowsJson = list.map(row_json, sort_rows(Rows)),
            Json = jobj([
                pair("missing", jarr([])),
                pair("rows", jarr(RowsJson)),
                pair("skein_cost", jnum("1")),
                pair("total", sum_json(Total))
            ]),
            Res = ok(write_json_sorted(Json))
         else if build_total(Calls, sum_empty) = error(E) then
            Res = error(E)
         else
            Res = error("cost total failed"))
     else if RowResult = error(E) then
        Res = error(E)
     else
        Res = error("cost rows failed")
    ).

:- func extract_calls(list(pair(string, maybe(call)))) = list(call).
extract_calls([]) = [].
extract_calls([_ - no | Rest]) = extract_calls(Rest).
extract_calls([_ - yes(Call) | Rest]) = [Call | extract_calls(Rest)].

:- func build_rows(list(call), list(row)) = maybe_error(list(row)).
build_rows([], Acc) = ok(Acc).
build_rows([Call | Rest], Acc) = Res :-
    Key = row_key(call_day(Call), call_model(Call), call_through(Call)),
    (if find_row(Acc, Key) = yes(OldSum) then
        (if sum_add(OldSum, Call) = ok(NewSum) then
            Res = build_rows(Rest, replace_row(Acc, Key, NewSum))
         else if sum_add(OldSum, Call) = error(E) then
            Res = error(E)
         else
            Res = error("sum failed"))
     else
        (if sum_add(sum_empty, Call) = ok(NewSum) then
            Res = build_rows(Rest, [row(Key, NewSum) | Acc])
         else if sum_add(sum_empty, Call) = error(E) then
            Res = error(E)
         else
            Res = error("sum failed"))
    ).

:- func find_row(list(row), row_key) = maybe(sum).
find_row([], _) = no.
find_row([row(K, S) | Rest], Key) = Res :-
    (if K = Key then Res = yes(S) else Res = find_row(Rest, Key)).

:- func replace_row(list(row), row_key, sum) = list(row).
replace_row([], _, _) = [].
replace_row([row(K, Old) | Rest], Key, Sum) = Res :-
    (if K = Key then Res = [row(K, Sum) | Rest]
     else Res = [row(K, Old) | replace_row(Rest, Key, Sum)]).

:- func build_total(list(call), sum) = maybe_error(sum).
build_total([], Total) = ok(Total).
build_total([Call | Rest], Total0) = Res :-
    (if sum_add(Total0, Call) = ok(Total1) then
        Res = build_total(Rest, Total1)
     else if sum_add(Total0, Call) = error(E) then
        Res = error(E)
     else
        Res = error("cost total failed")
    ).

:- func day_json(string) = json.
day_json(Day) = Res :-
    (if Day = "undated" then Res = jnull else Res = jstr(Day)).

:- func row_json(row) = json.
row_json(row(row_key(Day, Model, Through), Sum)) = jobj([
    pair("day", day_json(Day)),
    pair("model", jstr(Model)),
    pair("sum", sum_json(Sum)),
    pair("through", jstr(Through))
]).

:- func sum_json(sum) = json.
sum_json(Sum) = jobj([
    pair("plan", jnum(string.int_to_string(sum_plan(Sum)))),
    pair("settled", maybe_pico_json(sum_settled(Sum))),
    pair("unknown", jnum(string.int_to_string(sum_unknown(Sum))))
]).

:- func sort_rows(list(row)) = list(row).
sort_rows([]) = [].
sort_rows([R | Rest]) = insert_row(R, sort_rows(Rest)).

:- func insert_row(row, list(row)) = list(row).
insert_row(R, []) = [R].
insert_row(R, [R2 | Rest]) = Res :-
    R = row(K, _),
    R2 = row(K2, _),
    (if row_less(K, K2) = yes then Res = [R, R2 | Rest]
     else Res = [R2 | insert_row(R, Rest)]
    ).

:- func row_less(row_key, row_key) = bool.
row_less(row_key(D1, M1, T1), row_key(D2, M2, T2)) = Res :-
    (if D1 = "undated", D2 \= "undated" then Res = yes
     else if D1 \= "undated", D2 = "undated" then Res = no
     else if D1 \= D2 then Res = string_less(D1, D2)
     else if M1 \= M2 then Res = string_less(M1, M2)
     else Res = string_less(T1, T2)
    ).

:- func string_less(string, string) = bool.
string_less(A, B) = Res :-
    (if A = B then Res = no else Res = compare_chars(string.to_char_list(A), string.to_char_list(B))).

:- func compare_chars(list(char), list(char)) = bool.
compare_chars(A, B) = Res :-
    (if A = [], B = [] then Res = no
     else if A = [] then Res = yes
     else if B = [] then Res = no
     else if A = [C1 | R1], B = [C2 | R2] then
        N1 = char.to_int(C1),
        N2 = char.to_int(C2),
        (if N1 < N2 then Res = yes
         else if N1 > N2 then Res = no
         else Res = compare_chars(R1, R2))
     else Res = no
    ).

% ---------------------------------------------------------------------------
% Context report

context_json(State) = Res :-
    Ctx = context_of_records(state_records(State)),
    Percent = context.context_percent(Ctx, no),
    Warning = context.context_warning(Ctx, no),
    Json = jobj([
        pair("brief", jstr(context.context_brief(Ctx, no))),
        pair("can_be_shortened", bool_json(context.context_can_be_shortened(Ctx))),
        pair("estimated", jnum(string.int_to_string(context.context_estimated(Ctx)))),
        pair("measured", maybe_int_json(context.context_measured(Ctx))),
        pair("outputs", jnum(string.int_to_string(context.context_outputs(Ctx)))),
        pair("percent", maybe_int_json(Percent)),
        pair("rest", jnum(string.int_to_string(context.context_rest(Ctx)))),
        pair("warning", maybe_string_json(Warning)),
        pair("words", jstr(context.context_words(Ctx, no)))
    ]),
    Res = ok(write_json_sorted(Json)).

:- func context_of_records(list(record)) = context.context.
context_of_records(Records) = foldl_context(Records, context.context_empty).

:- func foldl_context(list(record), context.context) = context.context.
foldl_context([], Ctx) = Ctx.
foldl_context([R | Rest], Ctx0) = foldl_context(Rest, take_context(R, Ctx0)).

:- func take_context(record, context.context) = context.context.
take_context(R, Ctx) = Res :-
    (if R = rec_terms(T) then
        T = terms(_, System, Guidance, _, _, _, _, _, _, _, _, _, _, _),
        SystemLen = (if System = yes(S) then count_utf8(S) else 0),
        GuidanceLen = (if Guidance = yes(G) then count_utf8(G) else 0),
        Res = context.context_take_terms(Ctx, SystemLen, GuidanceLen)
     else if R = rec_say(Say) then
        Say = say_rec(Text, _, Piped, Pictures, _, _, _, _),
        PipedLen = (if Piped = yes(P) then count_utf8(P) else 0),
        Res = context.context_take_say(Ctx, count_utf8(Text), PipedLen,
            list.length(Pictures))
     else if R = rec_receipt(receipt_rec(_, _, out_tool(Tool))) then
        Tool = tool_result(_, _, Content, _),
        ShortLen = shortened_content_len(Content),
        Res = context.context_take_tool(Ctx, count_utf8(Content), ShortLen)
     else if R = rec_shortened(shortened_rec(Kept)) then
        KeptTokens = (if Kept = yes(newest(_, Tokens)) then yes(Tokens) else no),
        Res = context.context_take_shortened(Ctx, KeptTokens)
     else if R = rec_undone(undone_rec(Files, Asked, _)) then
        Res = context.context_take_undone(Ctx, count_utf8(Asked), list.map(count_utf8, Files))
     else if R = rec_receipt(receipt_rec(_, _, out_model(Reply))) then
        Reply = model_reply(Status, _, _, _, _, _, _, PromptTokens, _, _,
            CompletionTokens, _, _, Text, Calls, _, _, _, _, _),
        (if Status = reply_completed then
            ArgLens = list.map(tool_arg_len, Calls),
            Res = context.context_take_model_reply(Ctx, count_utf8(Text), ArgLens,
                PromptTokens, CompletionTokens)
         else
            Res = Ctx)
     else
        Res = Ctx
    ).

:- func tool_arg_len(tool_call) = int.
tool_arg_len(tool_call(_, _, tool_call_function(_, Args))) = count_utf8(Args).

:- func shortened_content_len(string) = maybe(int).
shortened_content_len(Content) = Res :-
    (if parse_json_text(Content) = yes(jobj(Fields)),
         obj_lookup(Fields, "output") = yes(jstr(Output)),
         count_utf8(Output) > 300 then
        Lines = rust_line_count(Output),
        Bytes = count_utf8(Output),
        Omitted = omitted_bytes_field(Fields),
        Replacement = shortened_notice(Lines, Bytes, Omitted, yes),
        Fields1 = set_field(Fields, "output", jstr(Replacement)),
        Fields2 = remove_field(Fields1, "omitted_bytes"),
        Res = yes(count_utf8(write_json_sorted(jobj(Fields2))))
     else
        Res = no
    ).

:- func omitted_bytes_field(list(pair(string, json))) = maybe(int).
omitted_bytes_field(Fields) = Res :-
    (if obj_lookup(Fields, "omitted_bytes") = yes(jnum(Raw)) then
        (if string.to_int(Raw, N) then Res = yes(N) else Res = no)
     else Res = no).

:- func shortened_notice(int, int, maybe(int), bool) = string.
shortened_notice(Lines, Bytes, Omitted, ByUser) = Res :-
    More = omitted_phrase(Omitted),
    Actor = notice_actor(ByUser),
    Res = "[from Skein: " ++ string.int_to_string(Lines) ++ " lines, " ++ string.int_to_string(Bytes)
        ++ " bytes" ++ More ++ " omitted by " ++ Actor ++ " to free context. Re-read any needed lines.]".

:- func omitted_phrase(maybe(int)) = string.
omitted_phrase(no) = "".
omitted_phrase(yes(N)) = ", plus " ++ string.int_to_string(N) ++ " previously truncated bytes".

:- func notice_actor(bool) = string.
notice_actor(yes) = "the user".
notice_actor(no) = "Skein".

:- func rust_line_count(string) = int.
rust_line_count(S) = Res :-
    (if S = "" then Res = 0
     else
        Chars = string.to_char_list(S),
        N = count_nl(Chars, 0),
        Ends = ends_nl(list.reverse(Chars)),
        (if Ends = yes then Res = N else Res = N + 1)
    ).

:- func ends_nl(list(char)) = bool.
ends_nl(Chars) = Res :-
    (if Chars = ['\n' | _] then Res = yes else Res = no).

:- func count_nl(list(char), int) = int.
count_nl([], Acc) = Acc.
count_nl([C | Rest], Acc) = Res :-
    (if C = '\n' then Res = count_nl(Rest, Acc + 1) else Res = count_nl(Rest, Acc)).

:- func set_field(list(pair(string, json)), string, json) = list(pair(string, json)).
set_field(Fields, Key, Value) = [Key - Value | remove_field(Fields, Key)].

:- func remove_field(list(pair(string, json)), string) = list(pair(string, json)).
remove_field([], _) = [].
remove_field([K - V | Rest], Key) = Res :-
    (if K = Key then Res = remove_field(Rest, Key)
     else Res = [K - V | remove_field(Rest, Key)]).
