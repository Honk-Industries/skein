:- module account_test.
:- interface.

:- import_module io.

:- pred main(io::di, io::uo) is det.

:- implementation.

:- import_module accounting.
:- import_module bool.
:- import_module context.
:- import_module int.
:- import_module integer.
:- import_module list.
:- import_module maybe.
:- import_module money.
:- import_module pair.
:- import_module policy.
:- import_module string.

:- pred check(string::in, bool::in, int::in, int::out, io::di, io::uo) is det.
check(Name, Condition, F0, F, !IO) :-
    ( Condition = yes ->
        F = F0
    ; F = F0 + 1,
        io.write_string("FAIL: ", !IO),
        io.write_string(Name, !IO),
        io.nl(!IO)
    ).

:- pred expect_str(string::in, string::in, string::in, int::in, int::out,
    io::di, io::uo) is det.
expect_str(Name, Actual, Expected, F0, F, !IO) :-
    ( Actual = Expected ->
        F = F0
    ; F = F0 + 1,
        io.write_string("FAIL: " ++ Name ++ "\n  expected: " ++ Expected
            ++ "\n  actual:   " ++ Actual ++ "\n", !IO)
    ).

:- pred expect_int(string::in, int::in, int::in, int::in, int::out,
    io::di, io::uo) is det.
expect_int(Name, Actual, Expected, F0, F, !IO) :-
    expect_str(Name, string.int_to_string(Actual), string.int_to_string(Expected),
        F0, F, !IO).

:- pred expect_pico(string::in, maybe_error(pico_usd)::in, string::in,
    int::in, int::out, io::di, io::uo) is det.
expect_pico(Name, Result, ExpectedDecimal, F0, F, !IO) :-
    ( Result = ok(P) ->
        Actual = money.to_decimal_string(P)
    ; Actual = "error"
    ),
    expect_str(Name, Actual, ExpectedDecimal, F0, F, !IO).

:- pred expect_error(string::in, maybe_error(T)::in, int::in, int::out,
    io::di, io::uo) is det.
expect_error(Name, Result, F0, F, !IO) :-
    ( Result = error(_) ->
        F = F0
    ; F = F0 + 1,
        io.write_string("FAIL: " ++ Name ++ " (expected an error)\n", !IO)
    ).

:- pred expect_error_contains(string::in, maybe_error(T)::in, string::in,
    int::in, int::out, io::di, io::uo) is det.
expect_error_contains(Name, Result, Needle, F0, F, !IO) :-
    ( Result = error(Message),
      string.sub_string_search(Message, Needle, _) ->
        F = F0
    ; F = F0 + 1,
        io.write_string("FAIL: " ++ Name ++ " (error must contain \""
            ++ Needle ++ "\")\n", !IO)
    ).

:- func usd(string) = pico_usd.
usd(S) = P :-
    ( money.parse_decimal_str(S, no) = ok(Value) ->
        P = Value
    ; P = money.pico_zero
    ).

:- func picos_str(pico_usd) = string.
picos_str(P) = integer.to_string(money.pico_picos(P)).

:- func add_n(pico_usd, int) = pico_usd.
add_n(P, N) =
    ( if N =< 0 then
        money.pico_zero
    else
        add_checked(add_n(P, N - 1), P)
    ).

:- func add_checked(pico_usd, pico_usd) = pico_usd.
add_checked(A, B) = P :-
    ( money.checked_add(A, B) = ok(Value) ->
        P = Value
    ; P = money.pico_zero
    ).

:- func mk_call(maybe(billing_outcome), bool, maybe(usage)) = call.
mk_call(Billing, OnPlan, Usage) =
    call("2026-12-28", "model", "through", Billing, OnPlan, Usage, no, no).

:- func mk_usage = usage.
mk_usage = usage(yes(10), no, yes(5), 100).

:- func complete_call(pico_usd) = call.
complete_call(P) = mk_call(yes(settled(P)), no, yes(mk_usage)).

:- func billing_none_call = call.
billing_none_call = mk_call(no, no, yes(mk_usage)).

:- func usage_none_call = call.
usage_none_call = mk_call(yes(settled(usd("1.00"))), no, no).

:- func lookup_entry(string, list(pair(string, maybe(call))))
    = maybe(call).
lookup_entry(_Id, []) = no.
lookup_entry(Id, [Key - Value | Rest]) =
    ( if Id = Key then Value else lookup_entry(Id, Rest) ).

:- func bool_eq(bool, bool) = bool.
bool_eq(A, B) = ( if A = B then yes else no ).

:- func max_pico = pico_usd.
max_pico = usd("170141183460469231731687303.715884105727").

:- func call_settled_billing(call) = maybe(billing_outcome).
call_settled_billing(Call) = accounting.call_billing(Call).

:- pred check_secret_list(list(string)::in, bool::in, int::in, int::out,
    io::di, io::uo) is det.
check_secret_list([], _, F, F, !IO).
check_secret_list([Name | Names], Expected, F0, F, !IO) :-
    Actual = policy.is_secret(Name),
    check("is_secret(" ++ Name ++ ") = "
        ++ ( if Expected = yes then "yes" else "no" ),
        bool_eq(Actual, Expected), F0, F1, !IO),
    check_secret_list(Names, Expected, F1, F, !IO).

:- pred check_hidden_list(list(string)::in, bool::in, int::in, int::out,
    io::di, io::uo) is det.
check_hidden_list([], _, F, F, !IO).
check_hidden_list([Name | Names], Expected, F0, F, !IO) :-
    Actual = policy.is_hidden(Name),
    check("is_hidden(" ++ Name ++ ") = "
        ++ ( if Expected = yes then "yes" else "no" ),
        bool_eq(Actual, Expected), F0, F1, !IO),
    check_hidden_list(Names, Expected, F1, F, !IO).

:- pred check_protected_list(list(string)::in, bool::in, int::in, int::out,
    io::di, io::uo) is det.
check_protected_list([], _, F, F, !IO).
check_protected_list([Name | Names], Expected, F0, F, !IO) :-
    Actual = policy.is_protected(Name),
    check("is_protected(" ++ Name ++ ") = "
        ++ ( if Expected = yes then "yes" else "no" ),
        bool_eq(Actual, Expected), F0, F1, !IO),
    check_protected_list(Names, Expected, F1, F, !IO).

:- pred test_money(int::in, int::out, io::di, io::uo) is det.
test_money(F0, F, !IO) :-
    expect_pico("parse 0", money.parse_decimal_str("0", no), "0.00", F0, F1, !IO),
    expect_pico("parse 0.0", money.parse_decimal_str("0.0", no), "0.00", F1, F2, !IO),
    expect_pico("parse tiny zero", money.parse_decimal_str("0.0000000000000000", no), "0.00", F2, F3, !IO),
    expect_pico("parse zero exponent", money.parse_decimal_str("0e18", no), "0.00", F3, F4, !IO),
    expect_pico("parse 0.000007725", money.parse_decimal_str("0.000007725", no), "0.000007725", F4, F5, !IO),
    expect_str("picos 0.000007725", picos_str(usd("0.000007725")), "7725000", F5, F6, !IO),
    expect_str("display 0.000007725", money.display_pico(usd("0.000007725")), "$0.000007725", F6, F7, !IO),
    expect_pico("parse 1.50", money.parse_decimal_str("1.50", no), "1.50", F7, F8, !IO),
    expect_str("display 1.50", money.display_pico(usd("1.50")), "$1.50", F8, F9, !IO),
    expect_pico("parse 7.725e-6", money.parse_decimal_str("7.725e-6", no), "0.000007725", F9, F10, !IO),
    expect_pico("parse plus and spaces", money.parse_decimal_str("  +1.50  ", no), "1.50", F10, F11, !IO),
    expect_pico("parse 1.", money.parse_decimal_str("1.", no), "1.00", F11, F12, !IO),
    expect_pico("parse .5", money.parse_decimal_str(".5", no), "0.50", F12, F13, !IO),
    expect_pico("parse 1e+3", money.parse_decimal_str("1e+3", no), "1000.00", F13, F14, !IO),
    expect_pico("parse 1e-3", money.parse_decimal_str("1e-3", no), "0.001", F14, F15, !IO),
    expect_pico("parse 0.1000000000000", money.parse_decimal_str("0.1000000000000", no), "0.10", F15, F16, !IO),
    expect_pico("parse 0.010", money.parse_decimal_str("0.010", no), "0.01", F16, F17, !IO),
    expect_pico("parse 123.456", money.parse_decimal_str("123.456", no), "123.456", F17, F18, !IO),
    expect_pico("parse 0.000000000001", money.parse_decimal_str("0.000000000001", no), "0.000000000001", F18, F19, !IO),
    expect_pico("parse 0.00000000001", money.parse_decimal_str("0.00000000001", no), "0.00000000001", F19, F20, !IO),
    expect_str("sum 1000 units picos", picos_str(add_n(usd("0.000007725"), 1000)), "7725000000", F20, F21, !IO),
    expect_str("sum 1000 units decimal", money.to_decimal_string(add_n(usd("0.000007725"), 1000)), "0.007725", F21, F22, !IO),
    expect_error("precision strict", money.parse_decimal_str("0.0000000000001", no), F22, F23, !IO),
    expect_pico("precision ceil", money.parse_decimal_str("0.0000000000001", yes), "0.000000000001", F23, F24, !IO),
    expect_error("precision 13 digits strict", money.parse_decimal_str("0.1234567890123", no), F24, F25, !IO),
    expect_pico("precision 13 digits ceil", money.parse_decimal_str("0.1234567890123", yes), "0.123456789013", F25, F26, !IO),
    expect_pico("exponent 18", money.parse_decimal_str("1e18", no), "1000000000000000000.00", F26, F27, !IO),
    expect_error_contains("exponent 19", money.parse_decimal_str("1e19", no), "exponent", F27, F28, !IO),
    expect_error_contains("exponent -31", money.parse_decimal_str("1e-31", no), "exponent", F28, F29, !IO),
    expect_error("exponent -30 strict", money.parse_decimal_str("1e-30", no), F29, F30, !IO),
    expect_pico("exponent -30 ceil", money.parse_decimal_str("1e-30", yes), "0.000000000001", F30, F31, !IO),
    expect_error("empty", money.parse_decimal_str("", no), F31, F32, !IO),
    expect_error("spaces empty", money.parse_decimal_str("   ", no), F32, F33, !IO),
    expect_error("negative", money.parse_decimal_str("-0.01", no), F33, F34, !IO),
    expect_error("negative zero", money.parse_decimal_str("-0", no), F34, F35, !IO),
    expect_error("NaN", money.parse_decimal_str("NaN", no), F35, F36, !IO),
    expect_error("nan lower", money.parse_decimal_str("nan", no), F36, F37, !IO),
    expect_error("Inf", money.parse_decimal_str("Inf", no), F37, F38, !IO),
    expect_error("infinity", money.parse_decimal_str("infinity", no), F38, F39, !IO),
    expect_error("dot only", money.parse_decimal_str(".", no), F39, F40, !IO),
    expect_error("double dot", money.parse_decimal_str("1.2.3", no), F40, F41, !IO),
    expect_error("letters", money.parse_decimal_str("abc", no), F41, F42, !IO),
    expect_error("empty exponent", money.parse_decimal_str("1e", no), F42, F43, !IO),
    expect_error("empty plus exponent", money.parse_decimal_str("1e+", no), F43, F44, !IO),
    expect_error("fractional exponent", money.parse_decimal_str("1e1.5", no), F44, F45, !IO),
    expect_error("space exponent", money.parse_decimal_str("1e 3", no), F45, F46, !IO),
    expect_error("double sign exponent", money.parse_decimal_str("1e--2", no), F46, F47, !IO),
    Max = money.pico_i128_max,
    MaxPicoResult = money.from_picos(Max),
    ( MaxPicoResult = ok(MaxPico) ->
        expect_str("i128 max decimal", money.to_decimal_string(MaxPico),
            "170141183460469231731687303.715884105727", F47, F48, !IO),
        expect_pico("parse i128 max",
            money.parse_decimal_str("170141183460469231731687303.715884105727", no),
            "170141183460469231731687303.715884105727", F48, F49, !IO),
        expect_error_contains("checked_add overflow",
            money.checked_add(MaxPico, usd("0.000000000001")), "overflow", F49, F50, !IO)
    ; expect_str("i128 max from_picos", "error", "ok", F47, F48, !IO),
        F50 = F48
    ),
    expect_error_contains("parse over i128 max",
        money.parse_decimal_str("170141183460469231731687303.715884105728", no),
        "overflow", F50, F51, !IO),
    expect_error_contains("from_picos over i128 max",
        money.from_picos(Max + integer.one), "bound", F51, F52, !IO),
    expect_error_contains("from_picos negative",
        money.from_picos(integer.negative_one), "negative", F52, F53, !IO),
    expect_str("json small", money.pico_to_json(money.pico_zero), "0", F53, F54, !IO),
    ( money.from_picos(money.pico_u64_max) = ok(U64Pico) ->
        expect_str("json u64 max", money.pico_to_json(U64Pico),
            "18446744073709551615", F54, F55, !IO)
    ; expect_str("json u64 max", "error", "ok", F54, F55, !IO)
    ),
    ( money.from_picos(money.pico_u64_max + integer.one) = ok(OverU64) ->
        expect_str("json over u64 max", money.pico_to_json(OverU64),
            "\"18446744073709551616\"", F55, F56, !IO)
    ; expect_str("json over u64 max", "error", "ok", F55, F56, !IO)
    ),
    expect_str("reported verified zero",
        picos_str_or_none(money.reported_cost_picos(verified_zero("local"))),
        "some 0", F56, F57, !IO),
    expect_str("reported settled",
        picos_str_or_none(money.reported_cost_picos(settled(usd("1.50")))),
        "some 1500000000000", F57, F58, !IO),
    expect_str("reported not metered",
        picos_str_or_none(money.reported_cost_picos(not_metered)),
        "none", F58, F59, !IO),
    expect_str("reported unknown none",
        picos_str_or_none(money.reported_cost_picos(unknown("x", no))),
        "none", F59, F60, !IO),
    Long = "1." ++ string.duplicate_char('0', 39) ++ "1",
    expect_error("huge digits negative shift strict",
        money.parse_decimal_str(Long, no), F60, F61, !IO),
    expect_pico("huge digits negative shift ceil",
        money.parse_decimal_str(Long, yes), "1.000000000001", F61, F62, !IO),
    expect_str("reported unknown some",
        picos_str_or_none(money.reported_cost_picos(unknown("x", yes(usd("2.00"))))),
        "some 2000000000000", F62, F, !IO).

:- func picos_str_or_none(maybe(pico_usd)) = string.
picos_str_or_none(no) = "none".
picos_str_or_none(yes(P)) = "some " ++ picos_str(P).

:- pred test_accounting(int::in, int::out, io::di, io::uo) is det.
test_accounting(F0, F, !IO) :-
    expect_str("sum empty cells", join_strings(sum_cells(sum_empty), ","), "-,-,-", F0, F1, !IO),
    expect_str("sum empty fields", sum_fields_json(sum_empty),
        "{\"plan\":0,\"settled\":null,\"unknown\":0}", F1, F2, !IO),
    ( sum_add(sum_empty, mk_call(yes(settled(usd("1.50"))), no, no)) = ok(S1) ->
        expect_str("sum settled cell", join_strings(sum_cells(S1), ","),
            "$1.50,-,-", F2, F3, !IO),
        expect_str("sum settled fields", sum_fields_json(S1),
            "{\"plan\":0,\"settled\":\"$1.50\",\"unknown\":0}", F3, F4, !IO),
        ( sum_add(S1, mk_call(yes(verified_zero("local")), no, no)) = ok(S2) ->
            expect_str("sum verified zero", join_strings(sum_cells(S2), ","),
                "$1.50,-,-", F4, F5, !IO),
            ( sum_add(S2, mk_call(yes(not_metered), no, no)) = ok(S3) ->
                expect_str("sum not metered plan", join_strings(sum_cells(S3), ","),
                    "$1.50,-,1", F5, F6, !IO),
                ( sum_add(S3, mk_call(no, yes, no)) = ok(S4) ->
                    expect_str("sum none on plan", join_strings(sum_cells(S4), ","),
                        "$1.50,-,2", F6, F7, !IO),
                    ( sum_add(S4, mk_call(no, no, no)) = ok(S5) ->
                        expect_str("sum none unknown", join_strings(sum_cells(S5), ","),
                            "$1.50,1,2", F7, F8, !IO),
                        ( sum_add(S5, mk_call(yes(unknown("x", yes(usd("99.00")))), no, no)) = ok(S6) ->
                            expect_str("sum unknown reported not settled",
                                join_strings(sum_cells(S6), ","),
                                "$1.50,2,2", F8, F9, !IO)
                        ; expect_str("sum unknown reported not settled", "error", "ok", F8, F9, !IO)
                        )
                    ; expect_str("sum none unknown", "error", "ok", F7, F8, !IO),
                        F9 = F8
                    )
                ; expect_str("sum none on plan", "error", "ok", F6, F7, !IO),
                    F9 = F7
                )
            ; expect_str("sum not metered plan", "error", "ok", F5, F6, !IO),
                F9 = F6
            )
        ; expect_str("sum verified zero", "error", "ok", F4, F5, !IO),
            F9 = F5
        )
    ; expect_str("sum settled", "error", "ok", F2, F3, !IO),
        F9 = F3
    ),
    ( sum_add(sum_empty, mk_call(yes(verified_zero("local")), no, no)) = ok(SZero) ->
        expect_str("sum verified zero from empty",
            join_strings(sum_cells(SZero), ","), "$0.00,-,-", F9, F10, !IO)
    ; expect_str("sum verified zero from empty", "error", "ok", F9, F10, !IO)
    ),
    ( sum_add(sum_empty, mk_call(yes(unknown("x", no)), no, no)) = ok(SU) ->
        expect_str("sum unknown only fields", sum_fields_json(SU),
            "{\"plan\":0,\"settled\":null,\"unknown\":1}", F10, F11, !IO)
    ; expect_str("sum unknown only fields", "error", "ok", F10, F11, !IO)
    ),
    ( sum_add(sum_empty, mk_call(yes(settled(max_pico)), no, no)) = ok(SMax) ->
        expect_error_contains("sum overflow",
            sum_add(SMax, mk_call(yes(settled(usd("0.000000000001"))), no, no)),
            "overflow", F11, F12, !IO)
    ; expect_str("sum overflow setup", "error", "ok", F11, F12, !IO)
    ),
    expect_int("rank billing none",
        call_known_rank(yes(billing_none_call)), 0, F12, F13, !IO),
    expect_int("rank usage none",
        call_known_rank(yes(usage_none_call)), 1, F13, F14, !IO),
    expect_int("rank complete",
        call_known_rank(yes(complete_call(usd("1.00")))), 2, F14, F15, !IO),
    expect_int("rank none", call_known_rank(no), 2, F15, F16, !IO),
    Dedup1 = dedup_calls([
        "a" - yes(billing_none_call),
        "a" - yes(complete_call(usd("2.00"))),
        "b" - yes(usage_none_call),
        "b" - yes(complete_call(usd("3.00"))),
        "c" - yes(complete_call(usd("4.00"))),
        "c" - yes(billing_none_call),
        "d" - no,
        "d" - yes(complete_call(usd("5.00"))),
        "e" - yes(complete_call(usd("6.00"))),
        "e" - yes(complete_call(usd("7.00")))
    ]),
    expect_int("dedup count", list.length(Dedup1), 5, F16, F17, !IO),
    ( lookup_entry("a", Dedup1) = yes(CallA),
      accounting.call_billing(CallA) = yes(settled(PA)) ->
        expect_str("dedup complete preferred over billing none",
            picos_str(PA), "2000000000000", F17, F18, !IO)
    ; expect_str("dedup complete preferred over billing none", "wrong", "ok", F17, F18, !IO)
    ),
    ( lookup_entry("b", Dedup1) = yes(CallB),
      accounting.call_usage(CallB) = yes(_) ->
        check("dedup complete preferred over usage none", yes, F18, F19, !IO)
    ; check("dedup complete preferred over usage none", no, F18, F19, !IO)
    ),
    ( lookup_entry("c", Dedup1) = yes(CallC),
      accounting.call_billing(CallC) = yes(settled(PC)) ->
        expect_str("dedup keeps earlier complete", picos_str(PC),
            "4000000000000", F19, F20, !IO)
    ; expect_str("dedup keeps earlier complete", "wrong", "ok", F19, F20, !IO)
    ),
    ( lookup_entry("d", Dedup1) = no ->
        check("dedup none has rank two", yes, F20, F21, !IO)
    ; check("dedup none has rank two", no, F20, F21, !IO)
    ),
    ( lookup_entry("e", Dedup1) = yes(CallE),
      accounting.call_billing(CallE) = yes(settled(PE)) ->
        expect_str("dedup equal rank keeps earlier", picos_str(PE),
            "6000000000000", F21, F22, !IO)
    ; expect_str("dedup equal rank keeps earlier", "wrong", "ok", F21, F22, !IO)
    ),
    expect_str("searches 0", searches_text(0), "0 searches", F22, F23, !IO),
    expect_str("searches 1", searches_text(1), "1 search", F23, F24, !IO),
    expect_str("searches 3", searches_text(3), "3 searches", F24, F25, !IO),
    expect_str("spend default searched_for",
        spend_searched_for(spend_default), "0 searches at an unreported price",
        F25, F26, !IO),
    check("spend default is nothing", spend_is_nothing(spend_default), F26, F27, !IO),
    check("spend settled not nothing",
        bool.not(spend_is_nothing(spend(usd("0.01"), 0, 0, 0, money.pico_zero, money.pico_zero))),
        F27, F28, !IO),
    check("spend unknown not nothing",
        bool.not(spend_is_nothing(spend(money.pico_zero, 1, 0, 0, money.pico_zero, money.pico_zero))),
        F28, F29, !IO),
    check("spend under way not nothing",
        bool.not(spend_is_nothing(spend(money.pico_zero, 0, 1, 0, money.pico_zero, money.pico_zero))),
        F29, F30, !IO),
    check("spend searches not nothing",
        bool.not(spend_is_nothing(spend(money.pico_zero, 0, 0, 1, money.pico_zero, money.pico_zero))),
        F30, F31, !IO),
    check("spend searched ignored by is_nothing",
        spend_is_nothing(spend(money.pico_zero, 0, 0, 0, usd("1.00"), money.pico_zero)),
        F31, F32, !IO),
    A = spend(usd("1.50"), 2, 1, 2, usd("0.25"), usd("1.00")),
    B = spend(usd("0.50"), 1, 2, 3, usd("0.25"), usd("2.00")),
    ( spend_plus(A, B) = ok(SumSpend) ->
        expect_str("spend plus settled", picos_str(spend_settled(SumSpend)),
            "2000000000000", F32, F33, !IO),
        expect_int("spend plus unknown", spend_unknown(SumSpend), 3, F33, F34, !IO),
        expect_int("spend plus under way", spend_under_way(SumSpend), 3, F34, F35, !IO),
        expect_int("spend plus searches", spend_searches(SumSpend), 5, F35, F36, !IO),
        expect_str("spend plus searched", picos_str(spend_searched(SumSpend)),
            "500000000000", F36, F37, !IO),
        expect_str("spend plus largest", picos_str(spend_largest(SumSpend)),
            "2000000000000", F37, F38, !IO)
    ; expect_str("spend plus", "error", "ok", F32, F33, !IO),
        F38 = F33
    ),
    ( spend_plus(spend(money.pico_zero, int.max_int, 0, 0, money.pico_zero, money.pico_zero),
                 spend(money.pico_zero, 5, 0, 0, money.pico_zero, money.pico_zero)) = ok(SSat) ->
        expect_int("spend plus saturates unknown", spend_unknown(SSat), int.max_int, F38, F39, !IO)
    ; expect_str("spend plus saturates unknown", "error", "ok", F38, F39, !IO)
    ),
    expect_error_contains("spend plus settled overflow",
        spend_plus(spend(max_pico, 0, 0, 0, money.pico_zero, money.pico_zero),
                   spend(usd("0.01"), 0, 0, 0, money.pico_zero, money.pico_zero)),
        "overflow", F39, F40, !IO),
    expect_error_contains("spend plus searched overflow",
        spend_plus(spend(money.pico_zero, 0, 0, 0, max_pico, money.pico_zero),
                   spend(money.pico_zero, 0, 0, 0, usd("0.01"), money.pico_zero)),
        "overflow", F40, F41, !IO),
    expect_estimate("estimate unknown zero largest none",
        spend_estimate(spend(usd("5.00"), 1, 0, 0, money.pico_zero, money.pico_zero)),
        "none", F41, F42, !IO),
    expect_estimate("estimate known",
        spend_estimate(spend(usd("1.50"), 0, 0, 0, usd("0.25"), money.pico_zero)),
        "some 1.75", F42, F43, !IO),
    expect_estimate("estimate unknown and under way",
        spend_estimate(spend(usd("1.50"), 2, 1, 0, usd("0.25"), usd("1.50"))),
        "some 6.25", F43, F44, !IO),
    expect_estimate("estimate under way only",
        spend_estimate(spend(usd("1.00"), 0, 2, 0, money.pico_zero, usd("1.50"))),
        "some 4.00", F44, F45, !IO),
    expect_estimate("estimate zero",
        spend_estimate(spend_default), "some 0.00", F45, F46, !IO),
    expect_error_contains("estimate too large",
        spend_estimate(spend(money.pico_zero, 2, 0, 0, money.pico_zero, max_pico)),
        "too large", F46, F47, !IO),
    expect_error_contains("estimate too large under way",
        spend_estimate(spend(money.pico_zero, 1, 1, 0, money.pico_zero, max_pico)),
        "too large", F47, F48, !IO),
    expect_estimate("estimate max exact",
        spend_estimate(spend(money.pico_zero, 1, 0, 0, money.pico_zero, max_pico)),
        "some 170141183460469231731687303.715884105727", F48, F49, !IO),
    expect_error_contains("estimate max plus searched overflow",
        spend_estimate(spend(money.pico_zero, 1, 0, 0, usd("0.000000000001"), max_pico)),
        "overflow", F49, F50, !IO),
    ( stop_amounts(stop_default) = ok(WarnStop) ->
        WarnStop = Warn - Stop,
        expect_str("stop default warn", money.display_pico(Warn), "$1.00", F50, F51, !IO),
        expect_str("stop default stop", money.display_pico(Stop), "$5.00", F51, F52, !IO)
    ; expect_str("stop default", "error", "ok", F50, F51, !IO),
        F52 = F51
    ),
    expect_error_contains("stop invalid order",
        stop_amounts(stop_config("2.00", "1.00")), "stop.stop_usd", F52, F53, !IO),
    expect_error_contains("stop zero",
        stop_amounts(stop_config("0", "0")), "stop.stop_usd", F53, F54, !IO),
    expect_error_contains("stop invalid usd",
        stop_amounts(stop_config("bad", "5.00")), "USD", F54, F55, !IO),
    expect_at_stop("at stop exactly",
        spend_is_at_stop_line(spend(usd("5.00"), 0, 0, 0, money.pico_zero, money.pico_zero), stop_default),
        "some yes", F55, F56, !IO),
    expect_at_stop("below stop",
        spend_is_at_stop_line(spend(usd("4.99"), 0, 0, 0, money.pico_zero, money.pico_zero), stop_default),
        "some no", F56, F57, !IO),
    expect_at_stop("none estimate not at stop",
        spend_is_at_stop_line(spend(money.pico_zero, 1, 0, 0, money.pico_zero, money.pico_zero), stop_default),
        "some no", F57, F58, !IO),
    expect_send("may send below stop",
        spend_may_send_request(spend(usd("1.00"), 0, 0, 0, money.pico_zero, money.pico_zero), stop_default, no),
        "allowed", F58, F59, !IO),
    expect_send("may send at stop",
        spend_may_send_request(spend(usd("5.00"), 0, 0, 0, money.pico_zero, money.pico_zero), stop_default, yes),
        "refused:the estimated cost of this thread, $5.00, has reached the stop line $5.00 of its role. Settled: $5.00. Unknown costs: 0",
        F59, F60, !IO),
    expect_send("may send searches clause",
        spend_may_send_request(spend(usd("5.00"), 0, 0, 2, money.pico_zero, money.pico_zero), stop_default, yes),
        "refused:the estimated cost of this thread, $5.00, has reached the stop line $5.00 of its role. Settled: $5.00. Unknown costs: 0. 2 searches at the price in the settings",
        F60, F61, !IO),
    expect_send("may send unknown no consent",
        spend_may_send_request(spend(money.pico_zero, 1, 0, 0, money.pico_zero, money.pico_zero), stop_default, no),
        "refused:the cost of 1 earlier request is unknown and can't be estimated; check the provider's records, then accept it with --accept-unknown-cost",
        F61, F62, !IO),
    expect_send("may send unknown two no consent",
        spend_may_send_request(spend(money.pico_zero, 2, 0, 0, money.pico_zero, money.pico_zero), stop_default, no),
        "refused:the cost of 2 earlier requests is unknown and can't be estimated; check the provider's records, then accept it with --accept-unknown-cost",
        F62, F63, !IO),
    expect_send("may send unknown consent",
        spend_may_send_request(spend(money.pico_zero, 1, 0, 0, money.pico_zero, money.pico_zero), stop_default, yes),
        "allowed", F63, F64, !IO),
    expect_error_contains("may send estimate too large with consent",
        spend_may_send_request(spend(money.pico_zero, 2, 0, 0, money.pico_zero, max_pico), stop_default, yes),
        "too large", F64, F65, !IO),
    expect_error_contains("may send invalid stop",
        spend_may_send_request(spend_default, stop_config("2.00", "1.00"), no),
        "stop.stop_usd", F65, F66, !IO),
    check("local free no events", bool.not(local_is_free([])), F66, F67, !IO),
    check("local free answered verified zero",
        local_is_free([intent_local, receipt(yes, verified_zero("local"))]),
        F67, F68, !IO),
    check("local free failed verified zero is not positive",
        bool.not(local_is_free([intent_local, receipt(no, verified_zero("local"))])),
        F68, F69, !IO),
    check("local free failed unknown then answered verified zero",
        local_is_free([intent_local, receipt(no, unknown("x", no)),
            receipt(yes, verified_zero("local"))]),
        F69, F70, !IO),
    check("local free failed unknown only",
        bool.not(local_is_free([intent_local, receipt(no, unknown("x", no))])),
        F70, F71, !IO),
    check("local free failed unknown reported",
        bool.not(local_is_free([intent_local, receipt(no, unknown("x", yes(usd("0.01"))))])),
        F71, F72, !IO),
    check("local free answered unknown none",
        bool.not(local_is_free([intent_local, receipt(yes, unknown("x", no))])),
        F72, F73, !IO),
    check("local free not metered",
        bool.not(local_is_free([intent_local, receipt(yes, not_metered)])),
        F73, F74, !IO),
    check("local free settled",
        bool.not(local_is_free([intent_local, receipt(yes, settled(usd("0.01")))])),
        F74, F75, !IO),
    check("local free non-local receipt ignored",
        bool.not(local_is_free([intent_other, receipt(yes, verified_zero("local"))])),
        F75, F76, !IO),
    check("local free other event ignored",
        local_is_free([intent_local, other_event, receipt(yes, verified_zero("local"))]),
        F76, F77, !IO),
    check("local free later failed verified zero keeps free",
        local_is_free([intent_local, receipt(yes, verified_zero("local")),
            receipt(no, verified_zero("local"))]),
        F77, F78, !IO),
    check("local free other intent stops checking receipts",
        local_is_free([intent_local, receipt(yes, verified_zero("local")),
            intent_other, receipt(no, unknown("x", yes(usd("1.00"))))]),
        F78, F, !IO).

:- func join_strings(list(string), string) = string.
join_strings([], _) = "".
join_strings([S | Ss], Separator) =
    ( if Ss = [] then
        S
    else
        S ++ Separator ++ join_strings(Ss, Separator)
    ).

:- pred expect_estimate(string::in, maybe_error(maybe(pico_usd))::in,
    string::in, int::in, int::out, io::di, io::uo) is det.
expect_estimate(Name, Result, Expected, F0, F, !IO) :-
    ( Result = ok(no) ->
        Actual = "none"
    ; Result = ok(yes(P)) ->
        Actual = "some " ++ money.to_decimal_string(P)
    ; Actual = "error"
    ),
    expect_str(Name, Actual, Expected, F0, F, !IO).

:- pred expect_at_stop(string::in, maybe_error(bool)::in, string::in,
    int::in, int::out, io::di, io::uo) is det.
expect_at_stop(Name, Result, Expected, F0, F, !IO) :-
    ( Result = ok(no) ->
        Actual = "some no"
    ; Result = ok(yes) ->
        Actual = "some yes"
    ; Actual = "error"
    ),
    expect_str(Name, Actual, Expected, F0, F, !IO).

:- pred expect_send(string::in, maybe_error(send_result)::in, string::in,
    int::in, int::out, io::di, io::uo) is det.
expect_send(Name, Result, Expected, F0, F, !IO) :-
    ( Result = ok(allowed) ->
        Actual = "allowed"
    ; Result = ok(refused(Message)) ->
        Actual = "refused:" ++ Message
    ; Actual = "error"
    ),
    expect_str(Name, Actual, Expected, F0, F, !IO).

:- pred test_context(int::in, int::out, io::di, io::uo) is det.
test_context(F0, F, !IO) :-
    expect_str("count 0", count_with_commas(0), "0", F0, F1, !IO),
    expect_str("count 999", count_with_commas(999), "999", F1, F2, !IO),
    expect_str("count 1000", count_with_commas(1000), "1,000", F2, F3, !IO),
    expect_str("count 1234567", count_with_commas(1234567), "1,234,567", F3, F4, !IO),
    expect_str("count 10000000", count_with_commas(10000000), "10,000,000", F4, F5, !IO),
    expect_str("round 0", round_tokens(0), "0", F5, F6, !IO),
    expect_str("round 999", round_tokens(999), "999", F6, F7, !IO),
    expect_str("round 1000", round_tokens(1000), "1k", F7, F8, !IO),
    expect_str("round 1050", round_tokens(1050), "1.1k", F8, F9, !IO),
    expect_str("round 1250", round_tokens(1250), "1.2k", F9, F10, !IO),
    expect_str("round 1350", round_tokens(1350), "1.4k", F10, F11, !IO),
    expect_str("round 1450", round_tokens(1450), "1.4k", F11, F12, !IO),
    expect_str("round 1500", round_tokens(1500), "1.5k", F12, F13, !IO),
    expect_str("round 1950", round_tokens(1950), "1.9k", F13, F14, !IO),
    expect_str("round 9999", round_tokens(9999), "10k", F14, F15, !IO),
    expect_str("round 10000", round_tokens(10000), "10k", F15, F16, !IO),
    expect_str("round 10499", round_tokens(10499), "10k", F16, F17, !IO),
    expect_str("round 10500", round_tokens(10500), "11k", F17, F18, !IO),
    expect_str("round 999499", round_tokens(999499), "999k", F18, F19, !IO),
    expect_str("round 999500", round_tokens(999500), "1M", F19, F20, !IO),
    expect_str("round 1000000", round_tokens(1000000), "1M", F20, F21, !IO),
    expect_str("round 1050000", round_tokens(1050000), "1.1M", F21, F22, !IO),
    expect_str("round 1250000", round_tokens(1250000), "1.2M", F22, F23, !IO),
    expect_str("round 1350000", round_tokens(1350000), "1.4M", F23, F24, !IO),
    expect_str("round 10000000", round_tokens(10000000), "10M", F24, F25, !IO),
    expect_int("context empty measured", 0, 0, F25, F26, !IO),
    ( context_percent(context_empty, no) = no ->
        check("percent no limit", yes, F26, F27, !IO)
    ; check("percent no limit", no, F26, F27, !IO)
    ),
    ( context_percent(context_empty, yes(0)) = no ->
        check("percent zero limit", yes, F27, F28, !IO)
    ; check("percent zero limit", no, F27, F28, !IO)
    ),
    expect_maybe_int("percent empty known limit",
        context_percent(context_empty, yes(100)), "some 0", F28, F29, !IO),
    expect_maybe_int("percent 205 of 250",
        context_percent(context(yes(205), 0, 0, 0), yes(250)), "some 82", F29, F30, !IO),
    expect_maybe_int("percent 205+20 of 250",
        context_percent(context(yes(205), 20, 0, 0), yes(250)), "some 90", F30, F31, !IO),
    expect_maybe_int("percent min 999",
        context_percent(context(yes(int.max_int), int.max_int, 0, 0), yes(1)),
        "some 999", F31, F32, !IO),
    expect_maybe_int("percent saturation",
        context_percent(context(yes(int.max_int), int.max_int, 0, 0), yes(int.max_int)),
        "some 100", F32, F33, !IO),
    expect_maybe_int("percent below one",
        context_percent(context(no, 5, 0, 0), yes(1000)), "some 0", F33, F34, !IO),
    check("nearly full at 80",
        context_is_nearly_full(context(yes(80), 0, 0, 0), yes(100)), F34, F35, !IO),
    check("not nearly full at 79",
        bool.not(context_is_nearly_full(context(yes(79), 0, 0, 0), yes(100))),
        F35, F36, !IO),
    expect_maybe_str("warning 80",
        context_warning(context(yes(80), 0, 0, 0), yes(100)),
        "some " ++ nearly_text, F36, F37, !IO),
    expect_maybe_str("warning 79",
        context_warning(context(yes(79), 0, 0, 0), yes(100)),
        "none", F37, F38, !IO),
    expect_maybe_str("warning 100",
        context_warning(context(yes(100), 0, 0, 0), yes(100)),
        "some " ++ nearly_text, F38, F39, !IO),
    expect_maybe_str("warning 101",
        context_warning(context(yes(101), 0, 0, 0), yes(100)),
        "some " ++ over_text, F39, F40, !IO),
    expect_maybe_str("warning no limit",
        context_warning(context(yes(101), 0, 0, 0), no),
        "none", F40, F41, !IO),
    expect_str("brief empty", context_brief(context_empty, no), "empty", F41, F42, !IO),
    expect_str("brief empty with limit", context_brief(context_empty, yes(100)), "empty", F42, F43, !IO),
    expect_str("brief measured", context_brief(context(yes(205), 0, 0, 0), yes(250)),
        "82%", F43, F44, !IO),
    expect_str("brief estimated adds tilde",
        context_brief(context(yes(205), 20, 0, 0), yes(250)), "~90%", F44, F45, !IO),
    expect_str("brief below one percent measured",
        context_brief(context(yes(100), 0, 0, 0), yes(100000)), "<1%", F45, F46, !IO),
    expect_str("brief below one percent estimate",
        context_brief(context(no, 5, 0, 0), yes(1000)), "<1%", F46, F47, !IO),
    expect_str("brief tokens no limit",
        context_brief(context(yes(205), 0, 0, 0), no), "205 tokens", F47, F48, !IO),
    expect_str("brief tokens estimate no limit",
        context_brief(context(yes(205), 20, 0, 0), no), "~225 tokens", F48, F49, !IO),
    expect_str("brief estimate only no limit",
        context_brief(context(no, 20, 0, 0), no), "~20 tokens", F49, F50, !IO),
    expect_str("brief measured zero empty",
        context_brief(context(yes(0), 0, 0, 0), no), "empty", F50, F51, !IO),
    expect_str("brief measured zero with estimate",
        context_brief(context(yes(0), 5, 0, 0), no), "~5 tokens", F51, F52, !IO),
    expect_str("brief round",
        context_brief(context(no, 1500, 0, 0), no), "~1.5k tokens", F52, F53, !IO),
    expect_str("words measured",
        context_words(context(yes(205), 0, 0, 0), yes(250)),
        "context 82% full: 205 of 250 tokens", F53, F54, !IO),
    expect_str("words measured plus estimate",
        context_words(context(yes(205), 20, 0, 0), yes(250)),
        "context 90% full: 205 measured + about 20 of 250 tokens", F54, F55, !IO),
    expect_str("words estimate only",
        context_words(context(no, 241, 0, 0), yes(250)),
        "context 96% full: about 241 of 250 tokens", F55, F56, !IO),
    expect_str("words no limit",
        context_words(context(yes(205), 0, 0, 0), no),
        "context 205 tokens, context size not set in the route", F56, F57, !IO),
    expect_str("words empty",
        context_words(context_empty, yes(250)), "context empty", F57, F58, !IO),
    expect_str("words commas",
        context_words(context(yes(1234567), 0, 0, 0), yes(10000000)),
        "context 12% full: 1,234,567 of 10,000,000 tokens", F58, F59, !IO),
    check("can shorten outputs zero",
        bool.not(context_can_be_shortened(context(yes(0), 0, 0, 0))), F59, F60, !IO),
    check("can shorten zero measured",
        context_can_be_shortened(context(no, 0, 1, 0)), F60, F61, !IO),
    check("can shorten boundary equal",
        context_can_be_shortened(context(yes(20), 0, 1, 0)), F61, F62, !IO),
    check("can shorten boundary above",
        bool.not(context_can_be_shortened(context(yes(21), 0, 1, 0))), F62, F63, !IO),
    check("can shorten measured plus estimated",
        context_can_be_shortened(context(yes(80), 20, 5, 0)), F63, F64, !IO),
    check("can shorten over",
        bool.not(context_can_be_shortened(context(yes(81), 20, 5, 0))), F64, F65, !IO),
    CAdd1 = context_add(context_empty, 0),
    expect_int("add 0 estimated", context_estimated(CAdd1), 0, F65, F66, !IO),
    expect_int("add 0 rest", context_rest(CAdd1), 0, F66, F67, !IO),
    CAdd2 = context_add(context_empty, 1),
    expect_int("add 1 estimated", context_estimated(CAdd2), 1, F67, F68, !IO),
    CAdd3 = context_add(context_empty, 4),
    expect_int("add 4 estimated", context_estimated(CAdd3), 1, F68, F69, !IO),
    CAdd4 = context_add(context_empty, 5),
    expect_int("add 5 estimated", context_estimated(CAdd4), 2, F69, F70, !IO),
    CAddSat = context_add(context(yes(10), int.max_int, 0, int.max_int), 4),
    expect_int("add saturates estimated", context_estimated(CAddSat), int.max_int, F70, F71, !IO),
    expect_int("add saturates rest", context_rest(CAddSat), int.max_int, F71, F72, !IO),
    CTerms = context_take_terms(context_empty, 400, 40),
    expect_int("take terms default estimated", context_estimated(CTerms), 110, F72, F73, !IO),
    expect_int("take terms default rest", context_rest(CTerms), 110, F73, F74, !IO),
    CTerms2 = context_take_terms(context(yes(50), 10, 2, 5), 400, 40),
    expect_int("take terms nondefault estimated", context_estimated(CTerms2), 60, F74, F75, !IO),
    ( context_measured(CTerms2) = no ->
        check("take terms clears measured", yes, F75, F76, !IO)
    ; check("take terms clears measured", no, F75, F76, !IO)
    ),
    CSay = context_take_say(context_empty, 400, 40, 1),
    expect_int("take say estimated", context_estimated(CSay), 2110, F76, F77, !IO),
    expect_int("take say outputs", context_outputs(CSay), 2000, F77, F78, !IO),
    expect_int("take say rest", context_rest(CSay), 110, F78, F79, !IO),
    CTool = context_take_tool(context_empty, 1000, yes(400)),
    expect_int("take tool estimated", context_estimated(CTool), 250, F79, F80, !IO),
    expect_int("take tool outputs", context_outputs(CTool), 150, F80, F81, !IO),
    expect_int("take tool rest", context_rest(CTool), 100, F81, F82, !IO),
    CToolNone = context_take_tool(context_empty, 1000, no),
    expect_int("take tool no shortened outputs", context_outputs(CToolNone), 250, F82, F83, !IO),
    expect_int("take tool no shortened rest", context_rest(CToolNone), 0, F83, F84, !IO),
    CShort1 = context_take_shortened(context(yes(100), 50, 120, 30), no),
    expect_int("shorten none estimated", context_estimated(CShort1), 30, F84, F85, !IO),
    expect_int("shorten none outputs", context_outputs(CShort1), 0, F85, F86, !IO),
    expect_int("shorten none rest", context_rest(CShort1), 30, F86, F87, !IO),
    ( context_measured(CShort1) = no ->
        check("shorten none clears measured", yes, F87, F88, !IO)
    ; check("shorten none clears measured", no, F87, F88, !IO)
    ),
    CShort2 = context_take_shortened(context(yes(100), 50, 120, 30), yes(80)),
    expect_int("shorten kept estimated", context_estimated(CShort2), 110, F88, F89, !IO),
    expect_int("shorten kept outputs", context_outputs(CShort2), 80, F89, F90, !IO),
    CShort3 = context_take_shortened(context(yes(0), 100, 150, 80), yes(30)),
    expect_int("shorten rest dominates", context_estimated(CShort3), 110, F90, F91, !IO),
    CUndone = context_take_undone(context_empty, 10, [100, 200]),
    expect_int("take undone estimated", context_estimated(CUndone), 111, F91, F92, !IO),
    expect_int("take undone rest", context_rest(CUndone), 111, F92, F93, !IO),
    CReply1 = context_take_model_reply(context_empty, 100, [10, 20], no, no),
    expect_int("take reply no prompt estimated", context_estimated(CReply1), 33, F93, F94, !IO),
    expect_int("take reply no prompt rest", context_rest(CReply1), 33, F94, F95, !IO),
    CReply2 = context_take_model_reply(context(no, 10, 5, 5), 100, [10, 20], yes(100), yes(20)),
    ( context_measured(CReply2) = yes(120) ->
        check("take reply measured sum", yes, F95, F96, !IO)
    ; check("take reply measured sum", no, F95, F96, !IO)
    ),
    expect_int("take reply completion estimated", context_estimated(CReply2), 0, F96, F97, !IO),
    CReply3 = context_take_model_reply(context_empty, 100, [10, 20], yes(100), no),
    ( context_measured(CReply3) = yes(100) ->
        check("take reply measured prompt", yes, F97, F98, !IO)
    ; check("take reply measured prompt", no, F97, F98, !IO)
    ),
    expect_int("take reply no completion estimated", context_estimated(CReply3), 33, F98, F, !IO).

:- pred expect_maybe_int(string::in, maybe(int)::in, string::in, int::in,
    int::out, io::di, io::uo) is det.
expect_maybe_int(Name, Result, Expected, F0, F, !IO) :-
    ( Result = no ->
        Actual = "none"
    ; Result = yes(N) ->
        Actual = "some " ++ string.int_to_string(N)
    ; Actual = "error"
    ),
    expect_str(Name, Actual, Expected, F0, F, !IO).

:- pred expect_maybe_str(string::in, maybe(string)::in, string::in, int::in,
    int::out, io::di, io::uo) is det.
expect_maybe_str(Name, Result, Expected, F0, F, !IO) :-
    ( Result = no ->
        Actual = "none"
    ; Result = yes(S) ->
        Actual = "some " ++ S
    ; Actual = "error"
    ),
    expect_str(Name, Actual, Expected, F0, F, !IO).

:- pred test_policy(int::in, int::out, io::di, io::uo) is det.
test_policy(F0, F, !IO) :-
    expect_str("skein folders", join_strings(policy.skein_folders, ","),
        ".config/skein,.local/state/skein", F0, F1, !IO),
    check_protected_list([
        ".git", "foo.git", ".GIT", "head", "HEAD", ".cargo", ".docker",
        ".env", ".env.local", ".env~", "id_rsa", ".ssh-old", "server.key.bak",
        ".mcp.json", ".claude", ".skein"
    ], yes, F1, F2, !IO),
    check_protected_list([
        "notes.txt", "myhead", "id_rsa.pub", ".cargo.toml", ".environment",
        ".sshfs", ".aws-sam", "monkey"
    ], no, F2, F3, !IO),
    check_secret_list([
        ".env", ".Env.local", ".env~", ".env.bak", ".env-old", ".env_backup",
        ".env copy", ".env2", "#.env#", ".env.swp", ".envrc", ".envrc.bak",
        ".SSH", ".ssh-old", ".ssh.bak", ".aws.backup",
        ".kube~", "Keychains copy", ".netrc.bak", ".npmrc-ci",
        ".pypirc~", ".pgpass.old", ".git-credentials.bak",
        ".credentials.json.bak", "deploy.PEM", "server.key.bak", "server.key~",
        "server.key.~1~", "server.pem copy", "server.pem.2025-01-31",
        "a.p12.old", "a.pfx-1", "#server.key#", ".server.key.swp", "ID_rsa",
        "id_rsa.bak", "id_rsa~", "id_rsa_work", "id_rsa.pub.bak", "id_rsa2",
        ".id_rsa.swp", "id_ed25519_sk", "id_ed25519.old", "ID_ECDSA.Bak"
    ], yes, F3, F4, !IO),
    check_secret_list([
        "notes.txt", ".cargo/config.toml", ".cargo/credentials-provider.md",
        "id_rsa.PUB", "id_ed25519.pub", "id_ed25519_sk.pub",
        "id_rsa_work.pub", "id_ed25519-cert.pub", ".environment",
        ".envoy.yaml", "env.bak", "#env#", ".aws-sam/build/template.yaml",
        ".sshfs", ".kubeconfig.md", "api.key.ts", "a.keyboard",
        "translations.key.json", "server.pem.txt", "a.key.swift",
        "a.key.copyright", "monkey", "keychains.md", "valid_rsa",
        "id_rsacalc.c", ".git", ".docker.bak"
    ], no, F4, F5, !IO),
    check_hidden_list([
        ".env", ".Env.local", ".env~", ".env.bak", ".env-old", ".env_backup",
        ".env copy", ".env2", "#.env#", ".env.swp", ".envrc", ".envrc.bak",
        ".SSH/config", ".ssh-old/config", ".ssh.bak/id", ".aws.backup/credentials",
        ".kube~/config", "Keychains copy/x", ".netrc.bak", ".npmrc-ci",
        ".pypirc~", ".pgpass.old", ".git-credentials.bak",
        ".credentials.json.bak", "deploy.PEM", "server.key.bak", "server.key~",
        "server.key.~1~", "server.pem copy", "server.pem.2025-01-31",
        "a.p12.old", "a.pfx-1", "#server.key#", ".server.key.swp", "ID_rsa",
        "id_rsa.bak", "id_rsa~", "id_rsa_work", "id_rsa.pub.bak", "id_rsa2",
        ".id_rsa.swp", "id_ed25519_sk", "id_ed25519.old", "ID_ECDSA.Bak",
        "id_dsa.pub/x", "id_dsa.pub/.env", "id_rsa.pub/key",
        ".cargo/credentials", ".Cargo/Credentials.toml",
        ".cargo/credentials.toml.bak", ".cargo/credentials~",
        ".docker/config.json", ".docker/config.json.bak"
    ], yes, F5, F6, !IO),
    check_hidden_list([
        "notes.txt", ".cargo/config.toml", ".cargo/credentials-provider.md",
        "id_rsa.PUB", "id_ed25519.pub", "id_ed25519_sk.pub",
        "id_rsa_work.pub", "id_ed25519-cert.pub", ".environment",
        ".envoy.yaml", "env.bak", "#env#", ".aws-sam/build/template.yaml",
        ".sshfs", ".kubeconfig.md", "api.key.ts", "a.keyboard",
        "translations.key.json", "server.pem.txt", "a.key.swift",
        "a.key.copyright", "monkey", "keychains.md", "valid_rsa",
        "id_rsacalc.c", "id_rsa.pub"
    ], no, F6, F7, !IO),
    check("copy empty", is_copy(""), F7, F8, !IO),
    check("copy local", bool.not(is_copy("local")), F8, F9, !IO),
    check("copy -old", is_copy("-old"), F9, F10, !IO),
    check("copy -older", bool.not(is_copy("-older")), F10, F11, !IO),
    check("copy ~", is_copy("~"), F11, F12, !IO),
    check("copy ~x", bool.not(is_copy("~x")), F12, F13, !IO),
    check("copy digit alone", bool.not(is_copy("2")), F13, F14, !IO),
    check("copy -2", is_copy("-2"), F14, F15, !IO),
    check("copy .bak", is_copy(".bak"), F15, F16, !IO),
    check("copy .bak1", is_copy(".bak1"), F16, F17, !IO),
    check("copy .bak.1", is_copy(".bak.1"), F17, F18, !IO),
    check("copy .baker", bool.not(is_copy(".baker")), F18, F19, !IO),
    check("copy .backup", is_copy(".backup"), F19, F20, !IO),
    check("copy .backups", bool.not(is_copy(".backups")), F20, F21, !IO),
    check("copy space copy 2", is_copy(" copy 2"), F21, F22, !IO),
    check("copy .~", is_copy(".~"), F22, F23, !IO),
    check("copy .~x", bool.not(is_copy(".~x")), F23, F24, !IO),
    check("copy .1-a", is_copy(".1-a"), F24, F25, !IO),
    check("copy .1a", bool.not(is_copy(".1a")), F25, F26, !IO),
    check("copy bak no separator", bool.not(is_copy("bak")), F26, F27, !IO),
    check("copy space bak", is_copy(" bak"), F27, F28, !IO),
    check("copy .swp", is_copy(".swp"), F28, F29, !IO),
    check("copy .swift", bool.not(is_copy(".swift")), F29, F30, !IO),
    check("begins no word empty", begins_no_word(""), F30, F31, !IO),
    check("begins no word x", bool.not(begins_no_word("x")), F31, F32, !IO),
    check("begins no word X", bool.not(begins_no_word("X")), F32, F33, !IO),
    check("begins no word digit", begins_no_word("1"), F33, F34, !IO),
    check("begins no word dash", begins_no_word("-"), F34, F35, !IO),
    check("begins no word underscore", begins_no_word("_"), F35, F36, !IO),
    check("secret key id_rsa", is_secret_key("id_rsa"), F36, F37, !IO),
    check("secret key ID_RSA", is_secret_key("ID_RSA"), F37, F38, !IO),
    check("secret key .id_rsa.swp", is_secret_key(".id_rsa.swp"), F38, F39, !IO),
    check("secret key #id_rsa#", is_secret_key("#id_rsa#"), F39, F40, !IO),
    check("secret key id_rsa2", is_secret_key("id_rsa2"), F40, F41, !IO),
    check("secret key id_rsa_work", is_secret_key("id_rsa_work"), F41, F42, !IO),
    check("secret key valid_rsa", bool.not(is_secret_key("valid_rsa")), F42, F43, !IO),
    check("secret key id_rsacalc.c", bool.not(is_secret_key("id_rsacalc.c")), F43, F44, !IO),
    check("public key id_rsa.pub", is_public_key("id_rsa.pub"), F44, F45, !IO),
    check("public key ID_ED25519.PUB", is_public_key("ID_ED25519.PUB"), F45, F46, !IO),
    check("public key id_ed25519_sk.pub", is_public_key("id_ed25519_sk.pub"), F46, F47, !IO),
    check("public key id_ed25519-cert.pub", is_public_key("id_ed25519-cert.pub"), F47, F48, !IO),
    check("public key id_rsa.pub.bak", bool.not(is_public_key("id_rsa.pub.bak")), F48, F49, !IO),
    check("public key id_rsa", bool.not(is_public_key("id_rsa")), F49, F50, !IO),
    expect_str("components /tmp/a",
        join_strings(path_components("/tmp/a"), "|"), "/|tmp|a", F50, F51, !IO),
    expect_str("components /", join_strings(path_components("/"), "|"), "/", F51, F52, !IO),
    expect_str("components //a", join_strings(path_components("//a"), "|"), "/|a", F52, F53, !IO),
    expect_str("components /tmp/a/",
        join_strings(path_components("/tmp/a/"), "|"), "/|tmp|a", F53, F54, !IO),
    expect_str("components /tmp/./a",
        join_strings(path_components("/tmp/./a"), "|"), "/|tmp|a", F54, F55, !IO),
    expect_str("components relative",
        join_strings(path_components("a/b"), "|"), "a|b", F55, F56, !IO),
    expect_str("components ./a",
        join_strings(path_components("./a"), "|"), ".|a", F56, F57, !IO),
    expect_str("components .", join_strings(path_components("."), "|"), ".", F57, F58, !IO),
    expect_str("components a/./b",
        join_strings(path_components("a/./b"), "|"), "a|b", F58, F59, !IO),
    expect_str("components empty",
        join_strings(path_components(""), "|"), "", F59, F60, !IO),
    expect_str("components parent",
        join_strings(path_components("../a"), "|"), "..|a", F60, F61, !IO),
    check("starts equal", path_starts_with("/tmp/a", "/tmp/a"), F61, F62, !IO),
    check("starts nested", path_starts_with("/tmp/a/b", "/tmp/a"), F62, F63, !IO),
    check("starts prefix confusion ab", bool.not(path_starts_with("/tmp/ab", "/tmp/a")), F63, F64, !IO),
    check("starts prefix confusion reverse", bool.not(path_starts_with("/tmp/a", "/tmp/ab")), F64, F65, !IO),
    check("starts trailing slash", path_starts_with("/tmp/a/", "/tmp/a"), F65, F66, !IO),
    check("starts dot component", path_starts_with("/tmp/./a/b", "/tmp/a"), F66, F67, !IO),
    check("starts root", path_starts_with("/tmp", "/"), F67, F68, !IO),
    check("starts root equal", path_starts_with("/", "/"), F68, F69, !IO),
    check("starts relative", path_starts_with("a/b", "a"), F69, F70, !IO),
    check("starts relative confusion", bool.not(path_starts_with("ab", "a")), F70, F71, !IO),
    check("starts longer base", bool.not(path_starts_with("a", "a/b")), F71, F72, !IO),
    check("starts parent component", path_starts_with("/tmp/a/../b", "/tmp/a"), F72, F73, !IO),
    expect_str("intersect nested",
        join_strings(intersect_canonical_paths(
            ["/tmp/a", "/tmp/a/b"], ["/tmp/a/b", "/tmp/c"]), "|"),
        "/tmp/a/b", F73, F74, !IO),
    expect_str("intersect duplicates",
        join_strings(intersect_canonical_paths(
            ["/tmp/a", "/tmp/a"], ["/tmp/a", "/tmp/a"]), "|"),
        "/tmp/a", F74, F75, !IO),
    expect_str("intersect preserve parent order",
        join_strings(intersect_canonical_paths(
            ["/tmp/b", "/tmp/a"], ["/tmp"]), "|"),
        "/tmp/b|/tmp/a", F75, F76, !IO),
    expect_str("intersect preserve specialist order",
        join_strings(intersect_canonical_paths(
            ["/tmp"], ["/tmp/z", "/tmp/y"]), "|"),
        "/tmp/z|/tmp/y", F76, F77, !IO),
    expect_str("intersect both nested",
        join_strings(intersect_canonical_paths(
            ["/tmp/a", "/tmp/a/b"], ["/tmp/a", "/tmp/a/b"]), "|"),
        "/tmp/a|/tmp/a/b", F77, F78, !IO),
    expect_str("intersect prefix confusion",
        join_strings(intersect_canonical_paths(
            ["/tmp/ab"], ["/tmp/a"]), "|"),
        "", F78, F79, !IO),
    expect_check_error("view empty reads",
        validate_view([], [], ["/Users/me"], []), "view.read", F79, F80, !IO),
    expect_check_error("view relative read",
        validate_view(["relative"], [], ["/Users/me"], []), "view.read", F80, F81, !IO),
    expect_check_error("view empty read path",
        validate_view([""], [], ["/Users/me"], []), "view.read", F81, F82, !IO),
    expect_check_ok("view normal project",
        validate_view(["/tmp/proj"], [], ["/Users/me"], []), F82, F83, !IO),
    expect_check_error("view home directory",
        validate_view(["/Users/me"], [], ["/Users/me"], []), "entire home", F83, F84, !IO),
    expect_check_error("view home ancestor",
        validate_view(["/Users"], [], ["/Users/me"], []), "entire home", F84, F85, !IO),
    expect_check_error("view root",
        validate_view(["/"], [], ["/Users/me"], []), "entire home", F85, F86, !IO),
    expect_check_error("view skein config",
        validate_view(["/Users/me/.config/skein"], [], ["/Users/me"], []),
        "Skein's keys and threads", F86, F87, !IO),
    expect_check_error("view skein state nested",
        validate_view(["/Users/me/.local/state/skein/threads"], [], ["/Users/me"], []),
        "Skein's keys and threads", F87, F88, !IO),
    expect_check_error("view traversal read",
        validate_view(["/tmp/a/../b"], [], ["/Users/me"], []),
        "traversal", F88, F89, !IO),
    expect_check_error("view control read",
        validate_view(["/tmp/\tproj"], [], ["/Users/me"], []),
        "control", F89, F90, !IO),
    expect_check_error("view write outside read",
        validate_view(["/tmp/proj"], ["/tmp/other"], ["/Users/me"], []),
        "not inside", F90, F91, !IO),
    expect_check_ok("view write inside read",
        validate_view(["/tmp/proj"], ["/tmp/proj/sub"], ["/Users/me"], []),
        F91, F92, !IO),
    expect_check_error("view write contains skein folder",
        validate_view(["/Users/me/.config"], ["/Users/me/.config"], ["/Users/me"], []),
        "must not access", F92, F93, !IO),
    expect_check_error("view write contains key",
        validate_view(["/tmp/proj"], ["/tmp/proj"], ["/Users/me"], ["/tmp/proj/key.txt"]),
        "must not access", F93, F94, !IO),
    expect_check_error("view write traversal",
        validate_view(["/tmp/proj"], ["/tmp/proj/../x"], ["/Users/me"], []),
        "traversal", F94, F95, !IO),
    check("write forbidden .git", write_path_forbidden("/tmp/proj/.git/config"), F95, F96, !IO),
    check("write forbidden .env", write_path_forbidden("/tmp/proj/.env"), F96, F97, !IO),
    check("write forbidden .env.local", write_path_forbidden("/tmp/proj/.env.local"), F97, F98, !IO),
    check("write forbidden cargo", write_path_forbidden("/tmp/proj/.cargo/credentials"), F98, F99, !IO),
    check("write forbidden key backup", write_path_forbidden("/tmp/proj/server.key.bak"), F99, F100, !IO),
    check("write forbidden docker", write_path_forbidden("/tmp/proj/.docker/config.json"), F100, F101, !IO),
    check("write forbidden mcp", write_path_forbidden("/tmp/proj/.mcp.json"), F101, F102, !IO),
    check("write forbidden ssh old", write_path_forbidden("/tmp/proj/.ssh-old/config"), F102, F103, !IO),
    check("write allowed notes", bool.not(write_path_forbidden("/tmp/proj/notes.txt")), F103, F104, !IO),
    check("write allowed public key", bool.not(write_path_forbidden("/tmp/proj/id_rsa.pub")), F104, F, !IO).

:- pred expect_check_ok(string::in, check_result::in, int::in, int::out,
    io::di, io::uo) is det.
expect_check_ok(Name, Result, F0, F, !IO) :-
    ( Result = check_error(Message) ->
        F = F0 + 1,
        io.write_string("FAIL: " ++ Name ++ " (unexpected error: "
            ++ Message ++ ")\n", !IO)
    ; F = F0
    ).

:- pred expect_check_error(string::in, check_result::in, string::in,
    int::in, int::out, io::di, io::uo) is det.
expect_check_error(Name, Result, Needle, F0, F, !IO) :-
    ( Result = check_error(Message),
      string.sub_string_search(Message, Needle, _) ->
        F = F0
    ; F = F0 + 1,
        io.write_string("FAIL: " ++ Name ++ " (expected error containing \""
            ++ Needle ++ "\")\n", !IO)
    ).

main(!IO) :-
    test_money(0, F1, !IO),
    test_accounting(F1, F2, !IO),
    test_context(F2, F3, !IO),
    test_policy(F3, F, !IO),
    ( F = 0 ->
        io.write_string("account_test: all tests passed\n", !IO)
    ; io.write_string("account_test: "
        ++ string.int_to_string(F) ++ " test(s) failed\n", !IO),
        io.set_exit_status(1, !IO)
    ).
