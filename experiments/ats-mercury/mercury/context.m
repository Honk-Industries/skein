:- module context.
% Context accounting matching shared/src/context.rs and
% src/context_usage.rs. Percent and token rounding use integer arithmetic;
% the 1,000..9,999 and >=999,500 formatting paths reproduce the binary64
% rounding of Rust's round() without using floating point.
% Record-taking functions accept lengths computed by the caller (and the
% shortened length, if any) because text decoding and truncation belong to
% the ATS side.
:- interface.

:- import_module bool.
:- import_module list.
:- import_module maybe.

:- type context
    --->    context(
                maybe(int),     % measured
                int,            % estimated
                int,            % outputs
                int             % rest
            ).

:- func context_empty = context.
:- func context_measured(context) = maybe(int).
:- func context_estimated(context) = int.
:- func context_outputs(context) = int.
:- func context_rest(context) = int.
:- func warn_threshold = int.
:- func nearly_text = string.
:- func over_text = string.

:- func context_add(context, int) = context.
:- func context_percent(context, maybe(int)) = maybe(int).
:- func context_is_nearly_full(context, maybe(int)) = bool.
:- func context_warning(context, maybe(int)) = maybe(string).
:- func context_brief(context, maybe(int)) = string.
:- func context_words(context, maybe(int)) = string.
:- func context_can_be_shortened(context) = bool.
:- func count_with_commas(int) = string.
:- func round_tokens(int) = string.

:- func context_take_terms(context, int, int) = context.
:- func context_take_say(context, int, int, int) = context.
:- func context_take_tool(context, int, maybe(int)) = context.
:- func context_take_shortened(context, maybe(int)) = context.
:- func context_take_undone(context, int, list(int)) = context.
:- func context_take_model_reply(context, int, list(int), maybe(int),
    maybe(int)) = context.

:- implementation.

:- import_module char.
:- import_module int.
:- import_module integer.
:- import_module string.

:- type bin64
    --->    bin64(integer, int).    % mantissa * 2^exponent

context_empty = context(no, 0, 0, 0).

context_measured(context(A, _, _, _)) = A.
context_estimated(context(_, A, _, _)) = A.
context_outputs(context(_, _, A, _)) = A.
context_rest(context(_, _, _, A)) = A.

warn_threshold = 80.
nearly_text = "Requests fail once the context is full".
over_text = "This exceeds the model's context size, so the request will probably fail".

:- func measured_or_zero(maybe(int)) = int.
measured_or_zero(yes(N)) = N.
measured_or_zero(no) = 0.

:- func sat_add(int, int) = int.
sat_add(A, B) =
    ( if A > int.max_int - B then int.max_int else A + B ).

:- func sat_sub(int, int) = int.
sat_sub(A, B) = ( if A =< B then 0 else A - B ).

:- func sat_mul(int, int) = int.
sat_mul(A, B) =
    ( A =< 0 -> 0
    ; B =< 0 -> 0
    ; A > int.max_int / B -> int.max_int
    ; A * B
    ).

:- func div_ceil4(int) = int.
div_ceil4(Bytes) =
    ( Bytes =< 0 -> 0
    ; Bytes mod 4 = 0 -> Bytes / 4
    ; Bytes / 4 + 1
    ).

:- func all_tokens(context) = int.
all_tokens(context(Measured, Estimated, _, _)) =
    sat_add(measured_or_zero(Measured), Estimated).

context_add(Context, Bytes) = Result :-
    Context = context(Measured, Estimated, Outputs, Rest),
    Tokens = div_ceil4(Bytes),
    Result = context(
        Measured,
        sat_add(Estimated, Tokens),
        Outputs,
        sat_add(Rest, Tokens)).

context_percent(Context, LimitMaybe) = Result :-
    All = all_tokens(Context),
    ( LimitMaybe = yes(Limit), Limit > 0 ->
        Numerator = integer.integer(All) * integer.integer(100),
        Denominator = integer.integer(Limit),
        Percent = integer.div(Numerator, Denominator),
        Cap = integer.integer(999),
        Capped = ( if Percent > Cap then Cap else Percent ),
        Result = yes(integer.det_to_int(Capped))
    ; Result = no
    ).

context_is_nearly_full(Context, Limit) = Result :-
    ( context_percent(Context, Limit) = yes(Percent), Percent >= 80 ->
        Result = yes
    ; Result = no
    ).

context_warning(Context, Limit) = Result :-
    ( context_percent(Context, Limit) = yes(Percent), Percent >= 80 ->
        ( Percent > 100 ->
            Result = yes(over_text)
        ; Result = yes(nearly_text)
        )
    ; Result = no
    ).

:- func show_usage(context, int, maybe(int)) = string.
show_usage(Context, N, Limit) = Result :-
    Percent = context_percent(Context, Limit),
    ( Percent = yes(0), N > 0, Limit = yes(_) ->
        Result = "<1%"
    ; Percent = yes(P) ->
        Result = string.int_to_string(P) ++ "%"
    ; Result = round_tokens(N) ++ " tokens"
    ).

:- func starts_with_less_than(string) = bool.
starts_with_less_than(S) = Result :-
    ( string.to_char_list(S) = [C | _] ->
        Result = ( if char.to_int(C) = 60 then yes else no )
    ; Result = no
    ).

context_brief(Context, Limit) = Result :-
    Context = context(Measured, _, _, _),
    All = all_tokens(Context),
    Whole = show_usage(Context, All, Limit),
    Counted =
        ( Measured = yes(M) ->
            yes(show_usage(context(yes(M), 0, 0, 0), M, Limit))
        ; no
        ),
    ( All = 0 ->
        Result = "empty"
    ; ( Counted = yes(Whole) ; starts_with_less_than(Whole) = yes ) ->
        Result = Whole
    ; Result = "~" ++ Whole
    ).

context_words(Context, Limit) = Result :-
    Context = context(Measured, Estimated, _, _),
    ( Measured = no, Estimated = 0 ->
        Result = "context empty"
    ; WhatResult = context_words_what(Measured, Estimated),
        WhatResult = What,
        Percent = context_percent(Context, Limit),
        ( Limit = yes(LimitTokens), Percent = yes(P) ->
            Result = "context " ++ string.int_to_string(P)
                ++ "% full: " ++ What ++ " of "
                ++ count_with_commas(LimitTokens) ++ " tokens"
        ; Result = "context " ++ What
            ++ " tokens, context size not set in the route"
        )
    ).

:- func context_words_what(maybe(int), int) = string.
context_words_what(Measured, Estimated) = Result :-
    ( Measured = yes(M), Estimated = 0 ->
        Result = count_with_commas(M)
    ; Measured = yes(M) ->
        Result = count_with_commas(M) ++ " measured + about "
            ++ count_with_commas(Estimated)
    ; Result = "about " ++ count_with_commas(Estimated)
    ).

context_can_be_shortened(Context) = Result :-
    Context = context(Measured, Estimated, Outputs, _Rest),
    MeasuredTokens = measured_or_zero(Measured),
    Left = integer.integer(Outputs) * integer.integer(20),
    Right = integer.integer(MeasuredTokens) + integer.integer(Estimated),
    ( Outputs > 0, Left >= Right ->
        Result = yes
    ; Result = no
    ).

count_with_commas(N) = Result :-
    Digits = string.to_char_list(string.int_to_string(N)),
    Len = list.length(Digits),
    Result = string.from_char_list(group_digits(Digits, Len, 0)).

:- func group_digits(list(char), int, int) = list(char).
group_digits([], _, _) = [].
group_digits([C | Cs], Len, Index) =
    ( if Index > 0, (Len - Index) mod 3 = 0 then
        [',', C | group_digits(Cs, Len, Index + 1)]
    else
        [C | group_digits(Cs, Len, Index + 1)]
    ).

round_tokens(N) = Result :-
    ( N >= 0, N =< 999 ->
        Result = string.int_to_string(N)
    ; N >= 1000, N =< 9999 ->
        Result = format_float_tenth(N, 1000, "k")
    ; N >= 10000, N =< 999499 ->
        Result = string.int_to_string((N + 500) / 1000) ++ "k"
    ; Result = format_float_tenth(N, 1000000, "M")
    ).

:- func pow2(int) = integer.
pow2(K) = ( if K =< 0 then integer.one else integer.two * pow2(K - 1) ).

:- func floor_log2_ratio(integer, integer) = int.
floor_log2_ratio(Num, Den) = Result :-
    ( Num >= Den ->
        Result = find_pos_exp(Num, Den, 0)
    ; Result = find_neg_exp(Num, Den, 0)
    ).

:- func find_pos_exp(integer, integer, int) = int.
find_pos_exp(Num, Den, E) =
    ( if Num >= Den * integer.two then
        find_pos_exp(Num, Den * integer.two, E + 1)
    else
        E
    ).

:- func find_neg_exp(integer, integer, int) = int.
find_neg_exp(Num, Den, E) =
    ( if Num < Den then
        find_neg_exp(Num * integer.two, Den, E - 1)
    else
        E
    ).

:- func round_quotient(integer, integer, integer) = integer.
round_quotient(Q, R, D) = Result :-
    TwiceR = R * integer.two,
    ( TwiceR > D ->
        Result = Q + integer.one
    ; TwiceR < D ->
        Result = Q
    ; integer.rem(Q, integer.two) = integer.one ->
        Result = Q + integer.one
    ; Result = Q
    ).

:- func rational_to_bin64(integer, integer) = bin64.
rational_to_bin64(Num, Den) = Result :-
    E = floor_log2_ratio(Num, Den),
    K = 52 - E,
    ( K >= 0 ->
        N = Num * pow2(K),
        D = Den
    ; N = Num,
        D = Den * pow2(-K)
    ),
    Q = integer.div(N, D),
    R = integer.rem(N, D),
    M0 = round_quotient(Q, R, D),
    Limit = pow2(53),
    ( M0 >= Limit ->
        M = pow2(52),
        E2 = E + 1
    ; M = M0,
        E2 = E
    ),
    Result = bin64(M, E2 - 52).

:- func n_as_bin64(int) = bin64.
n_as_bin64(N) = rational_to_bin64(integer.integer(N), integer.one).

:- func divide_bin64(bin64, int) = bin64.
divide_bin64(Bin, Divisor) = Result :-
    Bin = bin64(M, E),
    bin64(M2, E2) = rational_to_bin64(M, integer.integer(Divisor)),
    Result = bin64(M2, E2 + E).

:- func format_float_tenth(int, int, string) = string.
format_float_tenth(N, Divisor, Suffix) = Result :-
    B1 = n_as_bin64(N),
    B2 = divide_bin64(B1, Divisor),
    B2 = bin64(M, E),
    ScaledNum = M * integer.ten,
    ( E >= 0 ->
        T = ScaledNum * pow2(E)
    ; Den = pow2(-E),
        Q = integer.div(ScaledNum, Den),
        R = integer.rem(ScaledNum, Den),
        T = round_quotient(Q, R, Den)
    ),
    Whole = integer.div(T, integer.ten),
    Frac = integer.rem(T, integer.ten),
    WholeStr = integer.to_string(Whole),
    ( Frac = integer.zero ->
        Result = WholeStr ++ Suffix
    ; Result = WholeStr ++ "." ++ integer.to_string(Frac) ++ Suffix
    ).

context_take_terms(Context, SystemLen, ToolGuidanceLen) = Result :-
    Context = context(Measured, Estimated, Outputs, Rest),
    ( Measured = no, Estimated = 0, Outputs = 0, Rest = 0 ->
        C1 = context_add(Context, sat_add(SystemLen, ToolGuidanceLen))
    ; C1 = Context
    ),
    C1 = context(M1, E1, O1, R1),
    Result = context(no, sat_add(E1, measured_or_zero(M1)), O1, R1).

context_take_say(Context, TextLen, PipedLen, PictureCount) = Result :-
    C1 = context_add(Context, sat_add(TextLen, PipedLen)),
    C1 = context(M1, E1, O1, R1),
    Shown = sat_mul(PictureCount, 2000),
    Result = context(
        M1,
        sat_add(E1, Shown),
        sat_add(O1, Shown),
        R1).

context_take_tool(Context, ContentLen, ShortenedLenMaybe) = Result :-
    ShortenedLen =
        ( ShortenedLenMaybe = yes(L) -> L
        ; 0
        ),
    SavedBytes = sat_sub(ContentLen, ShortenedLen),
    Saved = SavedBytes / 4,
    C1 = context_add(Context, ContentLen),
    C1 = context(M1, E1, O1, R1),
    Result = context(
        M1,
        E1,
        sat_add(O1, Saved),
        sat_sub(R1, Saved)).

context_take_shortened(Context, KeptTokensMaybe) = Result :-
    Context = context(Measured, Estimated, Outputs, Rest),
    MeasuredTokens = measured_or_zero(Measured),
    All = sat_add(Estimated, MeasuredTokens),
    Kept =
        ( KeptTokensMaybe = yes(K) -> K
        ; 0
        ),
    Gone = sat_sub(Outputs, Kept),
    FromEstimate = sat_sub(All, Gone),
    FromRest = sat_add(Rest, Kept),
    NewEstimated =
        ( if FromEstimate >= FromRest then FromEstimate else FromRest ),
    Result = context(no, NewEstimated, Kept, Rest).

context_take_undone(Context, AskedLen, FileLens) = Result :-
    Extra = sum_file_lens(FileLens, 0),
    Bytes = sat_add(130, sat_add(AskedLen, Extra)),
    Result = context_add(Context, Bytes).

:- func sum_file_lens(list(int), int) = int.
sum_file_lens([], Acc) = Acc.
sum_file_lens([Len | Rest], Acc) =
    sum_file_lens(Rest, sat_add(Acc, sat_add(Len, 2))).

context_take_model_reply(Context, TextLen, ToolArgLens, PromptTokensMaybe,
        CompletionTokensMaybe) = Result :-
    Calls = sum_arg_lens(ToolArgLens, 0),
    Bytes = sat_add(TextLen, Calls),
    C1 = context_add(Context, Bytes),
    C1 = context(M1, E1, O1, R1),
    ( PromptTokensMaybe = yes(Sent) ->
        Completion =
            ( CompletionTokensMaybe = yes(C) -> C
            ; 0
            ),
        NewMeasured = yes(sat_add(Sent, Completion)),
        NewEstimated =
            ( CompletionTokensMaybe = yes(_) -> 0
            ; div_ceil4(Bytes)
            ),
        Result = context(NewMeasured, NewEstimated, O1, R1)
    ; Result = context(M1, E1, O1, R1)
    ).

:- func sum_arg_lens(list(int), int) = int.
sum_arg_lens([], Acc) = Acc.
sum_arg_lens([Len | Rest], Acc) =
    sum_arg_lens(Rest, sat_add(Acc, Len)).
