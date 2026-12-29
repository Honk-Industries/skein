:- module money.
:- interface.

:- import_module bool.
:- import_module integer.
:- import_module maybe.

:- type pico_usd.

:- type billing_outcome
    --->    verified_zero(string)
    ;       not_metered
    ;       settled(pico_usd)
    ;       unknown(string, maybe(pico_usd)).

:- func pico_per_usd = integer.
:- func pico_i128_max = integer.
:- func pico_u64_max = integer.
:- func pico_zero = pico_usd.

:- func from_picos(integer) = maybe_error(pico_usd).
:- func pico_picos(pico_usd) = integer.
:- func pico_is_zero(pico_usd) = bool.
:- func pico_leq(pico_usd, pico_usd) = bool.
:- func pico_lt(pico_usd, pico_usd) = bool.
:- func pico_geq(pico_usd, pico_usd) = bool.
:- func pico_gt(pico_usd, pico_usd) = bool.
:- func pico_max(pico_usd, pico_usd) = pico_usd.
:- func pico_min(pico_usd, pico_usd) = pico_usd.
:- func checked_add(pico_usd, pico_usd) = maybe_error(pico_usd).
:- func parse_decimal_str(string, bool) = maybe_error(pico_usd).
:- func to_decimal_string(pico_usd) = string.
:- func display_pico(pico_usd) = string.
:- func pico_to_json(pico_usd) = string.
:- func reported_cost_picos(billing_outcome) = maybe(pico_usd).

:- implementation.

:- import_module char.
:- import_module int.
:- import_module list.
:- import_module pair.
:- import_module string.

:- type pico_usd
    --->    pico_usd(integer).

:- type exp_split
    --->    no_exp(list(char))
    ;       with_exp(list(char), list(char)).

:- func i128_max_value = integer.
i128_max_value = integer.det_from_string("170141183460469231731687303715884105727").

:- func u64_max_value = integer.
u64_max_value = integer.det_from_string("18446744073709551615").

pico_per_usd = integer.integer(1000000000000).
pico_i128_max = i128_max_value.
pico_u64_max = u64_max_value.
pico_zero = pico_usd(integer.zero).

from_picos(Picos) = Result :-
    ( Picos < integer.zero ->
        Result = error("negative USD amount rejected: "
            ++ integer.to_string(Picos) ++ " picos")
    ; Picos > i128_max_value ->
        Result = error("USD amount exceeds i128 bound: "
            ++ integer.to_string(Picos) ++ " picos")
    ; Result = ok(pico_usd(Picos))
    ).

pico_picos(pico_usd(Picos)) = Picos.

pico_is_zero(P) = ( if pico_picos(P) = integer.zero then yes else no ).

pico_leq(A, B) = ( if pico_picos(A) =< pico_picos(B) then yes else no ).
pico_lt(A, B) = ( if pico_picos(A) < pico_picos(B) then yes else no ).
pico_geq(A, B) = ( if pico_picos(A) >= pico_picos(B) then yes else no ).
pico_gt(A, B) = ( if pico_picos(A) > pico_picos(B) then yes else no ).

pico_max(A, B) = ( if pico_geq(A, B) = yes then A else B ).
pico_min(A, B) = ( if pico_leq(A, B) = yes then A else B ).

checked_add(A, B) = Result :-
    Sum = pico_picos(A) + pico_picos(B),
    ( if Sum > i128_max_value then
        Result = error("PicoUsd addition overflow")
    else
        Result = ok(pico_usd(Sum))
    ).

parse_decimal_str(Raw, CeilRound) = Result :-
    Trimmed = trim_whitespace(Raw),
    ( Trimmed = "" ->
        Result = error("empty USD string")
    ; starts_with_char(Trimmed, '-') = yes ->
        Result = error("negative USD rejected: \"" ++ Trimmed ++ "\"")
    ; ( if string.remove_prefix("+", Trimmed, Unsigned0) then
            Unsigned = Unsigned0
        else
            Unsigned = Trimmed
        ),
        Lower = string.to_lower(Unsigned),
        ( ( Lower = "nan" ; Lower = "inf" ; Lower = "infinity" ) ->
            Result = error("non-finite USD rejected: \"" ++ Unsigned ++ "\"")
        ; ExpSplit = split_exponent(string.to_char_list(Unsigned)),
            ( ExpSplit = with_exp(MantChars, ExpChars) ->
                ExpResult = parse_exponent(ExpChars),
                ( ExpResult = ok(Exponent) ->
                    parse_mantissa_and_scale(Unsigned, MantChars, Exponent,
                        CeilRound, Result)
                ; ExpResult = error(E) ->
                    Result = error(E ++ ": \"" ++ Unsigned ++ "\"")
                ; Result = error("malformed USD exponent: \""
                    ++ Unsigned ++ "\"")
                )
            ; ExpSplit = no_exp(MantChars) ->
                parse_mantissa_and_scale(Unsigned, MantChars, 0,
                    CeilRound, Result)
            ; Result = error("malformed USD: \"" ++ Unsigned ++ "\"")
            )
        )
    ).

:- pred parse_mantissa_and_scale(string::in, list(char)::in, int::in, bool::in,
    maybe_error(pico_usd)::out) is det.
parse_mantissa_and_scale(Unsigned, MantChars, Exponent, CeilRound, Result) :-
    MantResult = split_mantissa(MantChars),
    ( MantResult = ok(IntChars - FracChars) ->
        Digits = drop_leading_zeros(IntChars ++ FracChars),
        ( if Digits = [] then
            Result = ok(pico_zero)
        else
            FracLen = list.length(FracChars),
            Shift = Exponent - FracLen + 12,
            DigitsInt = chars_to_integer(Digits),
            ( Shift >= 0 ->
                ( DigitsInt > i128_max_value ->
                    Result = error("USD integer overflow: \""
                        ++ Unsigned ++ "\"")
                ; ScaleResult = scale_up(DigitsInt, Shift),
                    ( ScaleResult = ok(Value) ->
                        Result = ok(pico_usd(Value))
                    ; ScaleResult = error(E) ->
                        Result = error(E ++ ": \"" ++ Unsigned ++ "\"")
                    ; Result = error("USD scale overflow: \""
                        ++ Unsigned ++ "\"")
                    )
                )
            ; Drop = -Shift,
                Len = list.length(Digits),
                ( Drop >= Len ->
                    ( CeilRound = yes ->
                        Result = ok(pico_usd(integer.one))
                    ; Result = error("USD precision finer than 1e-12 rejected: \""
                        ++ Unsigned ++ "\"")
                    )
                ; KeepLen = Len - Drop,
                    KeepChars = take_chars(KeepLen, Digits),
                    DroppedChars = drop_chars(KeepLen, Digits),
                    HasNonzeroDropped = any_nonzero_digit(DroppedChars),
                    KeepInt = chars_to_integer(KeepChars),
                    ( HasNonzeroDropped = yes, CeilRound = no ->
                        Result = error("USD precision finer than 1e-12 rejected: \""
                            ++ Unsigned ++ "\"")
                    ; KeepInt > i128_max_value ->
                        Result = error("USD integer overflow: \""
                            ++ Unsigned ++ "\"")
                    ; HasNonzeroDropped = yes ->
                        Rounded = KeepInt + integer.one,
                        ( Rounded > i128_max_value ->
                            Result = error("USD ceiling overflow: \""
                                ++ Unsigned ++ "\"")
                        ; Result = ok(pico_usd(Rounded))
                        )
                    ; Result = ok(pico_usd(KeepInt))
                    )
                )
            )
        )
    ; MantResult = error(E) ->
        Result = error(E ++ ": \"" ++ Unsigned ++ "\"")
    ; Result = error("malformed decimal USD: \"" ++ Unsigned ++ "\"")
    ).

:- func trim_whitespace(string) = string.
trim_whitespace(S) =
    string.from_char_list(drop_trailing_ws(drop_leading_ws(string.to_char_list(S)))).

:- func drop_leading_ws(list(char)) = list(char).
drop_leading_ws([]) = [].
drop_leading_ws([C | Cs]) =
    ( if char.is_whitespace(C) then drop_leading_ws(Cs) else [C | Cs] ).

:- func drop_trailing_ws(list(char)) = list(char).
drop_trailing_ws(Cs) = list.reverse(drop_leading_ws(list.reverse(Cs))).

:- func starts_with_char(string, char) = bool.
starts_with_char(S, C) = Result :-
    ( if string.to_char_list(S) = [First | _] then
        Result = ( if First = C then yes else no )
    else
        Result = no
    ).

:- func split_exponent(list(char)) = exp_split.
split_exponent(Cs) = split_exponent_acc(Cs, []).

:- func split_exponent_acc(list(char), list(char)) = exp_split.
split_exponent_acc([], Acc) = no_exp(list.reverse(Acc)).
split_exponent_acc([C | Cs], Acc) =
    ( if ( C = 'e' ; C = 'E' ) then
        with_exp(list.reverse(Acc), Cs)
    else
        split_exponent_acc(Cs, [C | Acc])
    ).

:- func parse_exponent(list(char)) = maybe_error(int).
parse_exponent(Chars) = Result :-
    ( Chars = ['+' | Rest] ->
        parse_exponent_digits(Rest, no, Result)
    ; Chars = ['-' | Rest] ->
        parse_exponent_digits(Rest, yes, Result)
    ; parse_exponent_digits(Chars, no, Result)
    ).

:- pred parse_exponent_digits(list(char)::in, bool::in,
    maybe_error(int)::out) is det.
parse_exponent_digits(Chars, Negative, Result) :-
    ( Chars = [] ->
        Result = error("malformed USD exponent")
    ; all_ascii_digits(Chars) = yes ->
        Magnitude = chars_to_integer(Chars),
        Signed = ( if Negative = yes then -Magnitude else Magnitude ),
        ( ( Signed < integer.integer(-30) ; Signed > integer.integer(18) ) ->
            Result = error("USD exponent out of safe range")
        ; Result = ok(integer.det_to_int(Signed))
        )
    ; Result = error("malformed USD exponent")
    ).

:- func split_mantissa(list(char)) = maybe_error(pair(list(char), list(char))).
split_mantissa(Cs) = Result :-
    ( find_dot(Cs, []) = yes(Before - After) ->
        ( ( Before = [], After = [] ) ->
            Result = error("malformed decimal USD")
        ; ( all_ascii_digits(Before) = yes, all_ascii_digits(After) = yes ) ->
            Result = ok(Before - After)
        ; Result = error("malformed decimal USD")
        )
    ; Cs \= [], all_ascii_digits(Cs) = yes ->
        Result = ok(Cs - [])
    ; Result = error("malformed decimal USD")
    ).

:- func find_dot(list(char), list(char)) = maybe(pair(list(char), list(char))).
find_dot([], _) = no.
find_dot([C | Cs], Acc) =
    ( if char.to_int(C) = 46 then
        yes(list.reverse(Acc) - Cs)
    else
        find_dot(Cs, [C | Acc])
    ).

:- func all_ascii_digits(list(char)) = bool.
all_ascii_digits([]) = yes.
all_ascii_digits([C | Cs]) =
    ( if is_ascii_digit(C) = yes, all_ascii_digits(Cs) = yes then yes else no ).

:- func is_ascii_digit(char) = bool.
is_ascii_digit(C) =
    ( if ( char.to_int(C) >= 48, char.to_int(C) =< 57 ) then yes else no ).

:- func drop_leading_zeros(list(char)) = list(char).
drop_leading_zeros([]) = [].
drop_leading_zeros([C | Cs]) =
    ( if C = '0' then drop_leading_zeros(Cs) else [C | Cs] ).

:- func any_nonzero_digit(list(char)) = bool.
any_nonzero_digit([]) = no.
any_nonzero_digit([C | Cs]) =
    ( if C \= '0' then yes else any_nonzero_digit(Cs) ).

:- func chars_to_integer(list(char)) = integer.
chars_to_integer(Cs) = integer.det_from_string(string.from_char_list(Cs)).

:- func take_chars(int, list(char)) = list(char).
take_chars(N, Cs) =
    ( N =< 0 -> []
    ; Cs = [] -> []
    ; Cs = [C | Rest] -> [C | take_chars(N - 1, Rest)]
    ; []
    ).

:- func drop_chars(int, list(char)) = list(char).
drop_chars(N, Cs) =
    ( N =< 0 -> Cs
    ; Cs = [] -> []
    ; Cs = [_ | Rest] -> drop_chars(N - 1, Rest)
    ; Cs
    ).

:- func scale_up(integer, int) = maybe_error(integer).
scale_up(Value, Count) = Result :-
    ( if Count =< 0 then
        Result = ok(Value)
    else
        Next = Value * integer.ten,
        ( if Next > i128_max_value then
            Result = error("USD scale overflow")
        else
            Result = scale_up(Next, Count - 1)
        )
    ).

to_decimal_string(P) = Result :-
    Picos = pico_picos(P),
    Whole = integer.div(Picos, pico_per_usd),
    Frac = integer.rem(Picos, pico_per_usd),
    WholeStr = integer.to_string(Whole),
    ( if Frac = integer.zero then
        Result = WholeStr ++ ".00"
    else
        FracRaw = integer.to_string(Frac),
        FracFull = pad_left(FracRaw, 12, '0'),
        FracTrimmed = trim_trailing_zeros(FracFull),
        ( if string.length(FracTrimmed) < 2 then
            Result = WholeStr ++ "." ++ pad_right(FracTrimmed, 2, '0')
        else
            Result = WholeStr ++ "." ++ FracTrimmed
        )
    ).

display_pico(P) = "$" ++ to_decimal_string(P).

pico_to_json(P) = Result :-
    Picos = pico_picos(P),
    ( if Picos =< u64_max_value then
        Result = integer.to_string(Picos)
    else
        Result = "\"" ++ integer.to_string(Picos) ++ "\""
    ).

reported_cost_picos(verified_zero(_)) = yes(pico_zero).
reported_cost_picos(settled(Cost)) = yes(Cost).
reported_cost_picos(not_metered) = no.
reported_cost_picos(unknown(_, Reported)) = Reported.

:- func pad_left(string, int, char) = string.
pad_left(S, Width, Fill) =
    ( if string.length(S) >= Width then S
    else pad_left(string.char_to_string(Fill) ++ S, Width, Fill)
    ).

:- func pad_right(string, int, char) = string.
pad_right(S, Width, Fill) =
    ( if string.length(S) >= Width then S
    else pad_right(S ++ string.char_to_string(Fill), Width, Fill)
    ).

:- func trim_trailing_zeros(string) = string.
trim_trailing_zeros(S) =
    string.from_char_list(
        list.reverse(drop_leading_zero_chars(list.reverse(string.to_char_list(S))))).

:- func drop_leading_zero_chars(list(char)) = list(char).
drop_leading_zero_chars([]) = [].
drop_leading_zero_chars([C | Cs]) =
    ( if C = '0' then drop_leading_zero_chars(Cs) else [C | Cs] ).
