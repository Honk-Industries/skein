:- module accounting.
:- interface.

:- import_module bool.
:- import_module list.
:- import_module maybe.
:- import_module pair.
:- import_module money.

:- type usage
    --->    usage(
                maybe(int),     % tokens_in
                maybe(int),     % tokens_cached
                maybe(int),     % tokens_out
                int             % ms
            ).

:- type call
    --->    call(
                string,                 % day
                string,                 % model
                string,                 % through
                maybe(billing_outcome), % billing
                bool,                   % on_a_plan
                maybe(usage),           % usage
                maybe(bool),            % by_subagent
                bool                    % search
            ).

:- type sum
    --->    sum(
                maybe(pico_usd),    % settled
                int,                % unknown
                int                 % plan
            ).

:- type spend
    --->    spend(
                pico_usd,   % settled
                int,        % unknown
                int,        % under_way
                int,        % searches
                pico_usd,   % searched
                pico_usd    % largest
            ).

:- type stop_config
    --->    stop_config(string, string). % warn_usd, stop_usd

:- type send_result
    --->    allowed
    ;       refused(string).

:- type local_event
    --->    intent_local
    ;       intent_other
    ;       receipt(bool, billing_outcome)   % answered, billing
    ;       other_event.

:- func usage_tokens_in(usage) = maybe(int).
:- func usage_tokens_cached(usage) = maybe(int).
:- func usage_tokens_out(usage) = maybe(int).
:- func usage_ms(usage) = int.

:- func call_day(call) = string.
:- func call_model(call) = string.
:- func call_through(call) = string.
:- func call_billing(call) = maybe(billing_outcome).
:- func call_on_a_plan(call) = bool.
:- func call_usage(call) = maybe(usage).
:- func call_by_subagent(call) = maybe(bool).
:- func call_search(call) = bool.

:- func sum_empty = sum.
:- func sum_add(sum, call) = maybe_error(sum).
:- func sum_settled(sum) = maybe(pico_usd).
:- func sum_unknown(sum) = int.
:- func sum_plan(sum) = int.
:- func sum_fields_json(sum) = string.
:- func sum_cells(sum) = list(string).

:- func call_known_rank(maybe(call)) = int.
:- func dedup_calls(list(pair(string, maybe(call))))
    = list(pair(string, maybe(call))).

:- func spend_default = spend.
:- func spend_settled(spend) = pico_usd.
:- func spend_unknown(spend) = int.
:- func spend_under_way(spend) = int.
:- func spend_searches(spend) = int.
:- func spend_searched(spend) = pico_usd.
:- func spend_largest(spend) = pico_usd.
:- func spend_plus(spend, spend) = maybe_error(spend).
:- func spend_estimate(spend) = maybe_error(maybe(pico_usd)).
:- func spend_is_nothing(spend) = bool.
:- func searches_text(int) = string.
:- func spend_searched_for(spend) = string.
:- func stop_default = stop_config.
:- func stop_amounts(stop_config) = maybe_error(pair(pico_usd, pico_usd)).
:- func spend_is_at_stop_line(spend, stop_config) = maybe_error(bool).
:- func spend_may_send_request(spend, stop_config, bool)
    = maybe_error(send_result).
:- func local_is_free(list(local_event)) = bool.

:- implementation.

:- import_module int.
:- import_module integer.
:- import_module string.

usage_tokens_in(usage(A, _, _, _)) = A.
usage_tokens_cached(usage(_, A, _, _)) = A.
usage_tokens_out(usage(_, _, A, _)) = A.
usage_ms(usage(_, _, _, A)) = A.

call_day(call(A, _, _, _, _, _, _, _)) = A.
call_model(call(_, A, _, _, _, _, _, _)) = A.
call_through(call(_, _, A, _, _, _, _, _)) = A.
call_billing(call(_, _, _, A, _, _, _, _)) = A.
call_on_a_plan(call(_, _, _, _, A, _, _, _)) = A.
call_usage(call(_, _, _, _, _, A, _, _)) = A.
call_by_subagent(call(_, _, _, _, _, _, A, _)) = A.
call_search(call(_, _, _, _, _, _, _, A)) = A.

:- func sat_add(int, int) = int.
sat_add(A, B) =
    ( if A > int.max_int - B then int.max_int else A + B ).

:- func sat_sub(int, int) = int.
sat_sub(A, B) = ( if A =< B then 0 else A - B ).

sum_empty = sum(no, 0, 0).

sum_settled(sum(Settled, _, _)) = Settled.
sum_unknown(sum(_, Unknown, _)) = Unknown.
sum_plan(sum(_, _, Plan)) = Plan.

sum_add(Sum0, Call) = Result :-
    Sum0 = sum(Settled, Unknown, Plan),
    Call = call(_, _, _, Billing, OnPlan, _, _, _),
    ( Billing = yes(settled(Cost)) ->
        sum_add_known(Settled, Cost, Unknown, Plan, Result)
    ; Billing = yes(verified_zero(_)) ->
        sum_add_known(Settled, pico_zero, Unknown, Plan, Result)
    ; Billing = yes(not_metered) ->
        Result = ok(sum(Settled, Unknown, sat_add(Plan, 1)))
    ; Billing = no, OnPlan = yes ->
        Result = ok(sum(Settled, Unknown, sat_add(Plan, 1)))
    ; Billing = no, OnPlan = no ->
        Result = ok(sum(Settled, sat_add(Unknown, 1), Plan))
    ; Billing = yes(unknown(_, _)) ->
        Result = ok(sum(Settled, sat_add(Unknown, 1), Plan))
    ; Result = error("invalid call billing state")
    ).

:- pred sum_add_known(maybe(pico_usd)::in, pico_usd::in, int::in, int::in,
    maybe_error(sum)::out) is det.
sum_add_known(Settled, Cost, Unknown, Plan, Result) :-
    ( Settled = yes(Old) ->
        Base = Old
    ; Base = pico_zero
    ),
    AddResult = money.checked_add(Base, Cost),
    ( AddResult = ok(NewSettled) ->
        Result = ok(sum(yes(NewSettled), Unknown, Plan))
    ; AddResult = error(E) ->
        Result = error(E)
    ; Result = error("PicoUsd addition overflow")
    ).

sum_fields_json(Sum) = Result :-
    Sum = sum(Settled, Unknown, Plan),
    SettledText =
        ( Settled = yes(S) -> "\"" ++ money.display_pico(S) ++ "\""
        ; "null"
        ),
    Result = "{\"plan\":" ++ string.int_to_string(Plan)
        ++ ",\"settled\":" ++ SettledText
        ++ ",\"unknown\":" ++ string.int_to_string(Unknown) ++ "}".

sum_cells(Sum) = Result :-
    Sum = sum(Settled, Unknown, Plan),
    SettledCell =
        ( Settled = yes(S) -> money.display_pico(S)
        ; "-"
        ),
    UnknownCell = ( if Unknown = 0 then "-" else string.int_to_string(Unknown) ),
    PlanCell = ( if Plan = 0 then "-" else string.int_to_string(Plan) ),
    Result = [SettledCell, UnknownCell, PlanCell].

call_known_rank(no) = 2.
call_known_rank(yes(Call)) = Rank :-
    Call = call(_, _, _, Billing, _, Usage, _, _),
    ( Billing = no ->
        Rank = 0
    ; Usage = no ->
        Rank = 1
    ; Rank = 2
    ).

dedup_calls(Entries) = list.reverse(fold_dedup(Entries, [])).

:- func fold_dedup(list(pair(string, maybe(call))),
    list(pair(string, maybe(call)))) = list(pair(string, maybe(call))).
fold_dedup([], Acc) = Acc.
fold_dedup([Id - Entry | Rest], Acc) =
    fold_dedup(Rest, insert_call(Acc, Id, Entry)).

:- func insert_call(list(pair(string, maybe(call))), string, maybe(call))
    = list(pair(string, maybe(call))).
insert_call([], Id, Entry) = [Id - Entry].
insert_call([OldId - OldEntry | Rest], Id, Entry) =
    ( if OldId = Id then
        ( if call_known_rank(OldEntry) < call_known_rank(Entry) then
            [OldId - Entry | Rest]
        else
            [OldId - OldEntry | Rest]
        )
    else
        [OldId - OldEntry | insert_call(Rest, Id, Entry)]
    ).

spend_default = spend(pico_zero, 0, 0, 0, pico_zero, pico_zero).

spend_settled(spend(A, _, _, _, _, _)) = A.
spend_unknown(spend(_, A, _, _, _, _)) = A.
spend_under_way(spend(_, _, A, _, _, _)) = A.
spend_searches(spend(_, _, _, A, _, _)) = A.
spend_searched(spend(_, _, _, _, A, _)) = A.
spend_largest(spend(_, _, _, _, _, A)) = A.

spend_plus(A, B) = Result :-
    A = spend(ASettled, AUnknown, AUnderWay, ASearches, ASearched, ALargest),
    B = spend(BSettled, BUnknown, BUnderWay, BSearches, BSearched, BLargest),
    SettledResult = money.checked_add(ASettled, BSettled),
    SearchedResult = money.checked_add(ASearched, BSearched),
    ( SettledResult = ok(Settled), SearchedResult = ok(Searched) ->
        Result = ok(spend(
            Settled,
            sat_add(AUnknown, BUnknown),
            sat_add(AUnderWay, BUnderWay),
            sat_add(ASearches, BSearches),
            Searched,
            money.pico_max(ALargest, BLargest)))
    ; SettledResult = error(E) ->
        Result = error(E)
    ; SearchedResult = error(E) ->
        Result = error(E)
    ; Result = error("PicoUsd addition overflow")
    ).

spend_estimate(Spend) = Result :-
    Spend = spend(Settled, Unknown, UnderWay, _, Searched, Largest),
    ( Unknown > 0, money.pico_is_zero(Largest) = yes ->
        Result = ok(no)
    ; Count = integer.integer(Unknown) + integer.integer(UnderWay),
        Product = money.pico_picos(Largest) * Count,
        ( Product > money.pico_i128_max ->
            Result = error("the estimated cost is too large to calculate")
        ; PlaceholderResult = money.from_picos(Product),
            ( PlaceholderResult = ok(Placeholders) ->
                FirstResult = money.checked_add(Settled, Placeholders),
                ( FirstResult = ok(First) ->
                    SecondResult = money.checked_add(First, Searched),
                    ( SecondResult = ok(Total) ->
                        Result = ok(yes(Total))
                    ; SecondResult = error(E) ->
                        Result = error(E)
                    ; Result = error("PicoUsd addition overflow")
                    )
                ; FirstResult = error(E) ->
                    Result = error(E)
                ; Result = error("PicoUsd addition overflow")
                )
            ; PlaceholderResult = error(E) ->
                Result = error(E)
            ; Result = error("PicoUsd conversion failed")
            )
        )
    ).

spend_is_nothing(Spend) = Result :-
    Spend = spend(Settled, Unknown, UnderWay, Searches, _, _),
    ( money.pico_is_zero(Settled) = yes, Unknown = 0,
      UnderWay = 0, Searches = 0 ->
        Result = yes
    ; Result = no
    ).

searches_text(N) =
    ( if N = 1 then
        "1 search"
    else
        string.int_to_string(N) ++ " searches"
    ).

spend_searched_for(Spend) = Result :-
    Spend = spend(_, _, _, Searches, _, _),
    Result = searches_text(Searches) ++ " at an unreported price".

stop_default = stop_config("1.00", "5.00").

stop_amounts(Config) = Result :-
    Config = stop_config(WarnUsd, StopUsd),
    WarnResult = money.parse_decimal_str(WarnUsd, no),
    StopResult = money.parse_decimal_str(StopUsd, no),
    ( WarnResult = ok(Warn), StopResult = ok(Stop) ->
        ( ( money.pico_is_zero(Stop) = yes ; money.pico_gt(Warn, Stop) = yes ) ->
            Result = error(
                "stop.stop_usd must be positive and at least as high as stop.warn_usd")
        ; Result = ok(pair(Warn, Stop))
        )
    ; WarnResult = error(E) ->
        Result = error(E)
    ; StopResult = error(E) ->
        Result = error(E)
    ; Result = error("invalid stop configuration")
    ).

spend_is_at_stop_line(Spend, Config) = Result :-
    Amounts = stop_amounts(Config),
    ( Amounts = error(E) ->
        Result = error(E)
    ; Amounts = ok(_ - Line) ->
        Estimate = spend_estimate(Spend),
        ( Estimate = error(E) ->
            Result = error(E)
        ; Estimate = ok(no) ->
            Result = ok(no)
        ; Estimate = ok(yes(Estimated)) ->
            Result = ok(money.pico_geq(Estimated, Line))
        ; Result = error("invalid estimate")
        )
    ; Result = error("invalid stop configuration")
    ).

:- func counted(int, string) = string.
counted(N, One) = Result :-
    Suffix = ( if N = 1 then "" else "s" ),
    Result = string.int_to_string(N) ++ " " ++ One ++ Suffix.

spend_may_send_request(Spend, Config, Consent) = Result :-
    Spend = spend(Settled, Unknown, _UnderWay, Searches, _Searched, _Largest),
    Amounts = stop_amounts(Config),
    ( Amounts = error(E) ->
        Result = error(E)
    ; Amounts = ok(_ - Line) ->
        Estimate = spend_estimate(Spend),
        ( Estimate = error(E) ->
            Result = error(E)
        ; Estimate = ok(no) ->
            ( Consent = yes ->
                Result = ok(allowed)
            ; Result = ok(refused(
                "the cost of " ++ counted(Unknown, "earlier request")
                ++ " is unknown and can't be estimated; check the provider's records, then accept it with --accept-unknown-cost"))
            )
        ; Estimate = ok(yes(Estimated)) ->
            ( money.pico_geq(Estimated, Line) = yes ->
                SearchClause =
                    ( if Searches = 0 then
                        ""
                    else
                        ". " ++ searches_text(Searches)
                        ++ " at the price in the settings"
                    ),
                Result = ok(refused(
                    "the estimated cost of this thread, "
                    ++ money.display_pico(Estimated)
                    ++ ", has reached the stop line "
                    ++ money.display_pico(Line)
                    ++ " of its role. Settled: "
                    ++ money.display_pico(Settled)
                    ++ ". Unknown costs: "
                    ++ string.int_to_string(Unknown)
                    ++ SearchClause))
            ; Result = ok(allowed)
            )
        ; Result = error("invalid estimate")
        )
    ; Result = error("invalid stop configuration")
    ).

local_is_free(Events) = local_is_free_acc(Events, no, no).

:- func local_is_free_acc(list(local_event), bool, bool) = bool.
local_is_free_acc([], _Local, Free) = Free.
local_is_free_acc([Event | Rest], Local, Free) = Result :-
    ( Event = intent_local ->
        Result = local_is_free_acc(Rest, yes, Free)
    ; Event = intent_other ->
        Result = local_is_free_acc(Rest, no, Free)
    ; Event = other_event ->
        Result = local_is_free_acc(Rest, Local, Free)
    ; Event = receipt(Answered, Billing) ->
        ( Local = yes ->
            ( Billing = verified_zero(_) ->
                NewFree =
                    ( if Answered = yes then yes else Free ),
                Result = local_is_free_acc(Rest, Local, NewFree)
            ; Billing = unknown(_, no), Answered = no ->
                Result = local_is_free_acc(Rest, Local, Free)
            ; Result = no
            )
        ; Result = local_is_free_acc(Rest, Local, Free)
        )
    ; Result = no
    ).
