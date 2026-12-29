% Typed journal records matching src/journal.rs serialization.
%
% Unknown record kinds and malformed required fields return a typed error.
% Unknown additional object fields are ignored, as requested for this
% experimental reader.

:- module records.

:- interface.

:- import_module bool.
:- import_module integer.
:- import_module ipc.
:- import_module list.
:- import_module maybe.
:- import_module pair.

:- type speaker
    --->    speaker_owner
    ;       speaker_piped
    ;       speaker_lead.

:- type why_end
    --->    why_stopped
    ;       why_limit
    ;       why_failed.

:- type ask_kind
    --->    ask_choice
    ;       ask_permission.

:- type api
    --->    api_chat
    ;       api_responses
    ;       api_claude_code.

:- type billing
    --->    billing_metered
    ;       billing_subscription
    ;       billing_local.

:- type delegation_style
    --->    delegation_manual
    ;       delegation_selective
    ;       delegation_balanced
    ;       delegation_aggressive.

:- type from_kind
    --->    from_user
    ;       from_project
    ;       from_skein.

:- type reply_status
    --->    reply_completed
    ;       reply_failed
    ;       reply_refused
    ;       reply_incomplete
    ;       reply_no_reply
    ;       reply_not_sent.

:- type billing_outcome
    --->    bo_settled(integer)
    ;       bo_verified_zero(string)
    ;       bo_not_metered
    ;       bo_unknown(string, maybe(integer)).

:- type picture
    --->    picture(string, string, string). % name, kind, data

:- type saved_file
    --->    saved_file(maybe(string), int, int). % blob, len, mode

:- type change
    --->    change(
                string,                     % path
                maybe(saved_file),          % before
                maybe(saved_file),          % after
                int,                        % added
                int,                        % removed
                string                      % patch
            ).

:- type newest
    --->    newest(int, int).               % after, tokens

:- type used
    --->    used(int, int, maybe(int)).     % user_us, system_us, peak_rss_bytes

:- type tool_call_function
    --->    tool_call_function(string, string). % name, arguments

:- type tool_call
    --->    tool_call(string, string, tool_call_function). % id, type, function

:- type tool_result
    --->    tool_result(bool, maybe(string), string, maybe(used)).
                % ran, error, content, used

:- type search_sent
    --->    search_sent(string, string, json, string).
                % by, url, body, price_usd

:- type search_ended
    --->    search_ended(bool, maybe(int), maybe(string), maybe(json), maybe(string)).
                % sent, http_status, search, counted, error

:- type search_service
    --->    search_service(string, string, string, string, string, string, string).
                % name, service, url, mode, credential_file, price_usd, checked_on

:- type role_origin
    --->    role_origin(from_kind, string). % from, like

:- type spend
    --->    spend(integer, int, int, int, integer, integer).
                % settled, unknown, under_way, searches, searched, largest

:- type fork_origin
    --->    fork_origin(string, int, maybe(spend)). % thread, records, not_copied

:- type conditional_price
    --->    conditional_price(
                maybe(int),                 % above_tokens
                list(string),               % days
                list(pair(string, string)), % hours
                maybe(string),              % input_usd
                maybe(string),              % cached_input_usd
                maybe(string),              % cache_write_usd
                maybe(string)               % output_usd
            ).

:- type price_config
    --->    price_config(
                string,                     % input_usd
                maybe(string),              % cached_input_usd
                maybe(string),              % cache_write_usd
                string,                     % output_usd
                maybe(string),              % request_usd
                list(conditional_price),    % conditional
                maybe(string),              % also
                string                      % checked_on
            ).

:- type route
    --->    route(
                string,                     % name
                string,                     % base_url
                string,                     % model
                billing,                    % billing
                list(string),               % providers
                maybe(string),              % effort
                bool,                       % effort_pinned
                maybe(string),              % tier
                maybe(string),              % key_file
                maybe(string),              % only_from
                maybe(string),              % only_as
                maybe(json)                 % settings (object)
            ).

:- type terms
    --->    terms(
                string,                     % folder
                maybe(string),              % system
                maybe(string),              % tool_guidance
                list(string),               % reads
                list(string),               % writes
                bool,                       % web
                maybe(search_service),      % search
                maybe(delegation_style),    % delegation
                bool,                       % delegation_pinned
                list(string),               % mcp
                list(string),               % tools
                maybe(role_origin),         % origin
                maybe(string),              % view_notice
                route                       % route
            ).

:- type model_request
    --->    model_request(
                api,                        % api
                string,                     % base_url
                maybe(billing),             % billing
                maybe(string),              % system
                json,                       % params
                string,                     % request_sha256
                maybe(price_config),        % price
                integer                     % reserved (picos)
            ).

:- type model_reply
    --->    model_reply(
                reply_status,               % status
                maybe(int),                 % http_status
                maybe(string),              % response_provider
                maybe(string),              % response_model
                maybe(string),              % response_effort
                maybe(string),              % response_tier
                maybe(string),              % response_id
                maybe(int),                 % prompt_tokens
                maybe(int),                 % cached_tokens
                maybe(int),                 % cache_write_tokens
                maybe(int),                 % completion_tokens
                maybe(int),                 % reasoning_tokens
                billing_outcome,            % billing
                string,                     % text
                list(tool_call),            % tool_calls
                list(json),                 % items
                maybe(string),              % request_id
                maybe(int),                 % again_in
                string,                     % raw
                maybe(string)               % error
            ).

:- type effect
    --->    eff_model(model_request)
    ;       eff_tool(tool_call)
    ;       eff_search(search_sent)
    ;       eff_renewal(string).

:- type outcome
    --->    out_model(model_reply)
    ;       out_tool(tool_result)
    ;       out_search(search_ended)
    ;       out_renewal(bool, maybe(string)).

:- type open_rec
    --->    open_rec(string, int, int, maybe(string), maybe(string), maybe(fork_origin)).
                % thread, renderer, unix_ms, role, version, forked_from

:- type say_rec
    --->    say_rec(
                string,                     % text
                maybe(speaker),             % by
                maybe(string),              % piped
                list(picture),              % pictures
                maybe(string),              % note
                list(string),               % with
                list(string),               % offers
                maybe(int)                  % after
            ).

:- type not_copied_rec
    --->    not_copied_rec(int, int).       % files, bytes

:- type changed_rec
    --->    changed_rec(string, list(change), maybe(string), list(string), list(string)).
                % id, files, doubt, ignored, lost

:- type page_rec
    --->    page_rec(
                string,                     % id
                int,                        % number
                list(string),               % way
                int,                        % read_at
                bool,                       % shared
                string,                     % sha256
                int,                        % bytes
                int,                        % hidden
                maybe(string),              % dated
                maybe(string),              % title
                string,                     % text
                list(string)                % links
            ).

:- type search_rec
    --->    search_rec(
                string,                     % id
                int,                        % number
                string,                     % by
                list(string),               % queries
                maybe(string),              % goal
                int,                        % asked_at
                bool,                       % shared
                int,                        % pages
                string,                     % text
                list(string)                % links
            ).

:- type undone_rec
    --->    undone_rec(list(string), string, list(string)). % files, asked, commands

:- type shortened_rec
    --->    shortened_rec(maybe(newest)).

:- type end_rec
    --->    end_rec(why_end, string).       % why, detail

:- type ask_rec
    --->    ask_rec(
                string,                     % id
                ask_kind,                   % ask_kind
                string,                     % title
                list(pair(string, string)), % facts
                list(pair(string, string)), % choices
                string,                     % waits
                maybe(string)               % tool_intent_id
            ).

:- type answer_rec
    --->    answer_rec(string, maybe(int), string, maybe(string)).
                % id, choice, text, granted

:- type withdraw_rec
    --->    withdraw_rec(string, string).   % id, why

:- type intent_rec
    --->    intent_rec(string, effect).     % id, effect

:- type receipt_rec
    --->    receipt_rec(string, int, outcome). % id, duration_ms, outcome

:- type record
    --->    rec_open(open_rec)
    ;       rec_terms(terms)
    ;       rec_say(say_rec)
    ;       rec_intent(intent_rec)
    ;       rec_receipt(receipt_rec)
    ;       rec_not_copied(not_copied_rec)
    ;       rec_changed(changed_rec)
    ;       rec_page(page_rec)
    ;       rec_search(search_rec)
    ;       rec_undone(undone_rec)
    ;       rec_shortened(shortened_rec)
    ;       rec_end(end_rec)
    ;       rec_ask(ask_rec)
    ;       rec_answer(answer_rec)
    ;       rec_withdraw(withdraw_rec).

:- type record_error
    --->    record_not_object
    ;       record_missing_kind
    ;       record_bad_kind(string)
    ;       record_unknown_kind(string)
    ;       record_field(string, string).

:- type record_result
    --->    record_ok(record)
    ;       record_error(record_error).

:- func parse_record(json) = record_result.

:- func record_error_message(record_error) = string.

% Pico-dollar helpers.  Values are arbitrary precision `integer`.
:- func parse_pico_json(json) = maybe(integer).
:- func pico_json(integer) = json.

% Parse a USD decimal string as money.rs does.  `CeilRound` selects the
% rounding rule used when more than 12 decimal places are present.
:- func parse_usd_decimal(string, bool) = maybe(integer).

% Helpers used by replay and events.
:- func search_service_recipient(search_service) = string.
:- func route_provider(route) = string.
:- func route_brief(route) = string.
:- func picture_bytes(picture) = int.
:- func used_cpu_ms(used) = int.
:- func model_request_may_cost(model_request) = bool.
:- func api_of_model_request(model_request) = api.

:- implementation.

:- import_module char.
:- import_module int.
:- import_module string.

:- type fp(T)
    --->    fp_ok(T)
    ;       fp_err(string).

% ---------------------------------------------------------------------------
% Primitive field readers

:- func get_string(list(pair(string, json)), string, string) = fp(string).
get_string(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = yes(jstr(S)) then
        Res = fp_ok(S)
     else if obj_lookup(Fields, Key) = yes(_) then
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be a string")
     else
        Res = fp_err(Kind ++ ": missing field " ++ Key)).

:- func get_opt_string(list(pair(string, json)), string, string) = fp(maybe(string)).
get_opt_string(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(jstr(S)) then
        Res = fp_ok(yes(S))
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be a string or null")).

:- func get_req_opt_string(list(pair(string, json)), string, string) = fp(maybe(string)).
get_req_opt_string(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(jstr(S)) then
        Res = fp_ok(yes(S))
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be a string or null")).

:- func get_bool_default(list(pair(string, json)), string, bool, string) = fp(bool).
get_bool_default(Fields, Key, Default, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok(Default)
     else if obj_lookup(Fields, Key) = yes(jbool(B)) then
        Res = fp_ok(B)
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be a boolean")).

:- func get_bool(list(pair(string, json)), string, string) = fp(bool).
get_bool(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = yes(jbool(B)) then
        Res = fp_ok(B)
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be a boolean")).

:- func parse_json_uint(json) = maybe(int).
parse_json_uint(Value) = Res :-
    (if Value = jnum(Raw), valid_uint_digits(Raw) = yes,
         string.to_int(Raw, N), N >= 0 then
        Res = yes(N)
     else
        Res = no).

:- func valid_uint_digits(string) = bool.
valid_uint_digits(S) = valid_uint_chars(string.to_char_list(S)).

:- func valid_uint_chars(list(char)) = bool.
valid_uint_chars([]) = no.
valid_uint_chars([C | Rest]) = B :-
    N = char.to_int(C),
    (if N >= 48, N =< 57 then B = valid_uint_rest(Rest) else B = no).

:- func valid_uint_rest(list(char)) = bool.
valid_uint_rest([]) = yes.
valid_uint_rest([C | Rest]) = B :-
    N = char.to_int(C),
    (if N >= 48, N =< 57 then B = valid_uint_rest(Rest) else B = no).

:- func get_int(list(pair(string, json)), string, string) = fp(int).
get_int(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = yes(V), parse_json_uint(V) = yes(N) then
        Res = fp_ok(N)
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be a non-negative integer")).

:- func get_opt_int(list(pair(string, json)), string, string) = fp(maybe(int)).
get_opt_int(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(V), parse_json_uint(V) = yes(N) then
        Res = fp_ok(yes(N))
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be a non-negative integer or null")).

:- func get_req_opt_int(list(pair(string, json)), string, string) = fp(maybe(int)).
get_req_opt_int(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(V), parse_json_uint(V) = yes(N) then
        Res = fp_ok(yes(N))
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be a non-negative integer or null")).

:- func get_string_list(list(pair(string, json)), string, list(string), string) = fp(list(string)).
get_string_list(Fields, Key, Default, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok(Default)
     else if obj_lookup(Fields, Key) = yes(jarr(Items)) then
        parse_string_items(Items, Kind ++ ": field " ++ Key) = Res
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be an array of strings")).

:- func get_req_string_list(list(pair(string, json)), string, string) = fp(list(string)).
get_req_string_list(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_err(Kind ++ ": missing field " ++ Key)
     else if obj_lookup(Fields, Key) = yes(jarr(Items)) then
        parse_string_items(Items, Kind ++ ": field " ++ Key) = Res
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be an array of strings")).

:- func parse_string_items(list(json), string) = fp(list(string)).
parse_string_items(Items, What) = Res :-
    (if Items = [] then
        Res = fp_ok([])
     else if Items = [jstr(S) | Rest] then
        ( parse_string_items(Rest, What) = fp_ok(Tail) ->
            Res = fp_ok([S | Tail])
        ; parse_string_items(Rest, What) = fp_err(E) ->
            Res = fp_err(E)
        ; Res = fp_err(What ++ ": expected string array"))
     else
        Res = fp_err(What ++ ": expected string array")).

:- func get_pairs(list(pair(string, json)), string, string) = fp(list(pair(string, string))).
get_pairs(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok([])
     else if obj_lookup(Fields, Key) = yes(jarr(Items)) then
        parse_pair_items(Items, Kind ++ ": field " ++ Key) = Res
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be an array of pairs")).

:- func parse_pair_items(list(json), string) = fp(list(pair(string, string))).
parse_pair_items(Items, What) = Res :-
    (if Items = [] then
        Res = fp_ok([])
     else if Items = [jarr([jstr(A), jstr(B)]) | Rest] then
        ( parse_pair_items(Rest, What) = fp_ok(Tail) ->
            Res = fp_ok([A - B | Tail])
        ; parse_pair_items(Rest, What) = fp_err(E) ->
            Res = fp_err(E)
        ; Res = fp_err(What ++ ": expected pair array"))
     else
        Res = fp_err(What ++ ": expected [string, string] pair")).

:- func get_json_required(list(pair(string, json)), string, string) = fp(json).
get_json_required(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = yes(V) then
        Res = fp_ok(V)
     else
        Res = fp_err(Kind ++ ": missing field " ++ Key)).

:- func get_pico(list(pair(string, json)), string, string) = fp(integer).
get_pico(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = yes(V), parse_pico_json(V) = yes(N) then
        Res = fp_ok(N)
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be a non-negative pico integer")).

:- func get_opt_pico(list(pair(string, json)), string, string) = fp(maybe(integer)).
get_opt_pico(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(V), parse_pico_json(V) = yes(N) then
        Res = fp_ok(yes(N))
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be a non-negative pico integer")).

% ---------------------------------------------------------------------------
% Pico-dollar parsing

parse_pico_json(Value) = Res :-
    (if Value = jnum(Raw) then
        (if valid_pico_digits(Raw) = yes, integer.from_string(Raw, N) then
            Res = yes(N)
         else
            Res = no)
     else if Value = jstr(S) then
        Trimmed = string.strip(S),
        (if string.remove_prefix(Trimmed, "+", After) then
            Raw = After
         else
            Raw = Trimmed),
        (if valid_pico_digits(Raw) = yes, integer.from_string(Raw, N) then
            Res = yes(N)
         else
            Res = no)
     else
        Res = no).

:- func valid_pico_digits(string) = bool.
valid_pico_digits(S) = valid_pico_chars(string.to_char_list(S)).

:- func valid_pico_chars(list(char)) = bool.
valid_pico_chars([]) = no.
valid_pico_chars([C | Rest]) = B :-
    N = char.to_int(C),
    (if N >= 48, N =< 57 then B = valid_pico_rest(Rest) else B = no).

:- func valid_pico_rest(list(char)) = bool.
valid_pico_rest([]) = yes.
valid_pico_rest([C | Rest]) = B :-
    N = char.to_int(C),
    (if N >= 48, N =< 57 then B = valid_pico_rest(Rest) else B = no).

pico_json(N) = Res :-
    Text = integer.to_string(N),
    (if N >= integer.zero, N =< max_u64_integer then
        Res = jnum(Text)
     else
        Res = jstr(Text)).

:- func max_u64_integer = integer.
max_u64_integer = integer.det_from_string("18446744073709551615").

parse_usd_decimal(Raw, CeilRound) = Res :-
    Trimmed = string.strip(Raw),
    (if Trimmed = "" then
        Res = no
     else if string.remove_prefix(Trimmed, "-", _) then
        Res = no
     else
        Unsigned = (if string.remove_prefix(Trimmed, "+", U) then U else Trimmed),
        Lower = ascii_lower(Unsigned),
        (if (Lower = "nan" ; Lower = "inf" ; Lower = "infinity") then
            Res = no
         else
            parse_usd_parts(Unsigned, Lower, CeilRound) = Res)).

:- func ascii_lower(string) = string.
ascii_lower(S) = string.from_char_list(map(ascii_lower_char, string.to_char_list(S))).

:- func ascii_lower_char(char) = char.
ascii_lower_char(C) = Out :-
    N = char.to_int(C),
    (if N >= 65, N =< 90 then Out = char.det_from_int(N + 32) else Out = C).

:- func parse_usd_parts(string, string, bool) = maybe(integer).
parse_usd_parts(Unsigned, Lower, CeilRound) = Res :-
    (if find_char('e', string.to_char_list(Lower)) = yes(At) then
        MantissaChars = take_n(At, string.to_char_list(Unsigned)),
        ExpChars = drop_n(At + 1, string.to_char_list(Unsigned)),
        ExpStr = string.from_char_list(ExpChars),
        (if string.to_int(ExpStr, Exp), Exp >= -30, Exp =< 18 then
            parse_usd_mantissa(string.from_char_list(MantissaChars), Exp, CeilRound) = Res
         else
            Res = no)
     else
        parse_usd_mantissa(Unsigned, 0, CeilRound) = Res).

:- func parse_usd_mantissa(string, int, bool) = maybe(integer).
parse_usd_mantissa(Mantissa, Exp, CeilRound) = Res :-
    (if find_char('.', string.to_char_list(Mantissa)) = yes(At) then
        IntPart = string.from_char_list(take_n(At, string.to_char_list(Mantissa))),
        FracPart = string.from_char_list(drop_n(At + 1, string.to_char_list(Mantissa)))
     else
        IntPart = Mantissa,
        FracPart = ""),
    (if (IntPart = "", FracPart = "") then
        Res = no
     else if (valid_usd_digits(IntPart) = yes, valid_usd_digits(FracPart) = yes) then
        Digits = IntPart ++ FracPart,
        TrimmedDigits = strip_leading_zeros(Digits),
        (if TrimmedDigits = "" then
            Res = yes(integer.zero)
         else
            Shift = Exp - string.length(FracPart) + 12,
            (if Shift >= 0 then
                (if integer.from_string(TrimmedDigits, Base) then
                    Res = yes(scale_up(Base, Shift))
                 else
                    Res = no)
             else
                Drop = -Shift,
                (if Drop >= string.length(TrimmedDigits) then
                    (if CeilRound = yes then Res = yes(integer.one) else Res = no)
                 else
                    KeepLen = string.length(TrimmedDigits) - Drop,
                    Keep = string.from_char_list(take_n(KeepLen, string.to_char_list(TrimmedDigits))),
                    Dropped = string.from_char_list(drop_n(KeepLen, string.to_char_list(TrimmedDigits))),
                    (if has_nonzero(Dropped) = yes then
                        (if CeilRound = no then
                            Res = no
                         else if integer.from_string(Keep, Base) then
                            Res = yes(Base + integer.one)
                         else
                            Res = no)
                     else if integer.from_string(Keep, Base) then
                        Res = yes(Base)
                     else
                        Res = no))
            ))
     else
        Res = no).

:- func valid_usd_digits(string) = bool.
valid_usd_digits(S) = valid_pico_rest(string.to_char_list(S)).

:- func strip_leading_zeros(string) = string.
strip_leading_zeros(S) = strip_leading_zeros_list(string.to_char_list(S), []).

:- func strip_leading_zeros_list(list(char), list(char)) = string.
strip_leading_zeros_list([], Acc) = string.from_char_list(list.reverse(Acc)).
strip_leading_zeros_list([C | Rest], Acc) = Res :-
    (if C = '0', Acc = [] then
        Res = strip_leading_zeros_list(Rest, Acc)
     else
        Res = strip_leading_zeros_list(Rest, [C | Acc])).

:- func scale_up(integer, int) = integer.
scale_up(N, K) = Res :-
    (if K =< 0 then Res = N else Res = scale_up(N * integer.ten, K - 1)).

:- func has_nonzero(string) = bool.
has_nonzero(S) = has_nonzero_chars(string.to_char_list(S)).

:- func has_nonzero_chars(list(char)) = bool.
has_nonzero_chars([]) = no.
has_nonzero_chars([C | Rest]) = B :-
    (if C = '0' then B = has_nonzero_chars(Rest) else B = yes).

:- func find_char(char, list(char)) = maybe(int).
find_char(Target, Chars) = find_char_acc(Target, Chars, 0).

:- func find_char_acc(char, list(char), int) = maybe(int).
find_char_acc(_, [], _) = no.
find_char_acc(Target, [C | Rest], N) = Res :-
    (if C = Target then Res = yes(N) else Res = find_char_acc(Target, Rest, N + 1)).

:- func take_n(int, list(char)) = list(char).
take_n(N, Chars) = Res :-
    (if N =< 0 then Res = []
     else if Chars = [C | Rest] then Res = [C | take_n(N - 1, Rest)]
     else Res = []).

:- func drop_n(int, list(char)) = list(char).
drop_n(N, Chars) = Res :-
    (if N =< 0 then Res = Chars
     else if Chars = [_ | Rest] then Res = drop_n(N - 1, Rest)
     else Res = []).

% ---------------------------------------------------------------------------
% Small enum and nested parsers

:- func parse_speaker(string) = fp(speaker).
parse_speaker(S) = Res :-
    (if S = "owner" then Res = fp_ok(speaker_owner)
     else if S = "piped" then Res = fp_ok(speaker_piped)
     else if S = "lead" then Res = fp_ok(speaker_lead)
     else Res = fp_err("unknown speaker: " ++ S)).

:- func parse_opt_speaker(maybe(string)) = fp(maybe(speaker)).
parse_opt_speaker(no) = fp_ok(no).
parse_opt_speaker(yes(S)) = Res :-
    ( parse_speaker(S) = fp_ok(Sp) -> Res = fp_ok(yes(Sp))
    ; parse_speaker(S) = fp_err(E) -> Res = fp_err(E)
    ; Res = fp_err("bad speaker")).

:- func parse_why(string) = fp(why_end).
parse_why(S) = Res :-
    (if S = "stopped" then Res = fp_ok(why_stopped)
     else if S = "limit" then Res = fp_ok(why_limit)
     else if S = "failed" then Res = fp_ok(why_failed)
     else Res = fp_err("unknown end reason: " ++ S)).

:- func parse_ask_kind(string) = fp(ask_kind).
parse_ask_kind(S) = Res :-
    (if S = "choice" then Res = fp_ok(ask_choice)
     else if S = "permission" then Res = fp_ok(ask_permission)
     else Res = fp_err("unknown ask kind: " ++ S)).

:- func parse_api(string) = fp(api).
parse_api(S) = Res :-
    (if S = "chat" then Res = fp_ok(api_chat)
     else if S = "responses" then Res = fp_ok(api_responses)
     else if S = "claude_code" then Res = fp_ok(api_claude_code)
     else Res = fp_err("unknown api: " ++ S)).

:- func parse_billing(string) = fp(billing).
parse_billing(S) = Res :-
    (if S = "metered" then Res = fp_ok(billing_metered)
     else if S = "subscription" then Res = fp_ok(billing_subscription)
     else if S = "local" then Res = fp_ok(billing_local)
     else Res = fp_err("unknown billing: " ++ S)).

:- func parse_opt_billing(maybe(string)) = fp(maybe(billing)).
parse_opt_billing(no) = fp_ok(no).
parse_opt_billing(yes(S)) = Res :-
    ( parse_billing(S) = fp_ok(B) -> Res = fp_ok(yes(B))
    ; parse_billing(S) = fp_err(E) -> Res = fp_err(E)
    ; Res = fp_err("bad billing")).

:- func parse_delegation(string) = fp(delegation_style).
parse_delegation(S) = Res :-
    (if S = "manual" then Res = fp_ok(delegation_manual)
     else if S = "selective" then Res = fp_ok(delegation_selective)
     else if S = "balanced" then Res = fp_ok(delegation_balanced)
     else if S = "aggressive" then Res = fp_ok(delegation_aggressive)
     else Res = fp_err("unknown delegation style: " ++ S)).

:- func parse_opt_delegation(maybe(string)) = fp(maybe(delegation_style)).
parse_opt_delegation(no) = fp_ok(no).
parse_opt_delegation(yes(S)) = Res :-
    ( parse_delegation(S) = fp_ok(D) -> Res = fp_ok(yes(D))
    ; parse_delegation(S) = fp_err(E) -> Res = fp_err(E)
    ; Res = fp_err("bad delegation")).

:- func parse_from(string) = fp(from_kind).
parse_from(S) = Res :-
    (if S = "user" then Res = fp_ok(from_user)
     else if S = "project" then Res = fp_ok(from_project)
     else if S = "skein" then Res = fp_ok(from_skein)
     else Res = fp_err("unknown role origin: " ++ S)).

:- func parse_reply_status(string) = fp(reply_status).
parse_reply_status(S) = Res :-
    (if S = "completed" then Res = fp_ok(reply_completed)
     else if S = "failed" then Res = fp_ok(reply_failed)
     else if S = "refused" then Res = fp_ok(reply_refused)
     else if S = "incomplete" then Res = fp_ok(reply_incomplete)
     else if S = "no_reply" then Res = fp_ok(reply_no_reply)
     else if S = "not_sent" then Res = fp_ok(reply_not_sent)
     else Res = fp_err("unknown reply status: " ++ S)).

:- func parse_picture(json) = fp(picture).
parse_picture(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_string(Fields, "name", "picture") = fp_ok(Name),
            get_string(Fields, "kind", "picture") = fp_ok(Kind),
            get_string(Fields, "data", "picture") = fp_ok(Data)
        then Res = fp_ok(picture(Name, Kind, Data))
        else Res = fp_err("malformed picture"))
     else Res = fp_err("picture must be an object")).

:- func parse_pictures(list(pair(string, json)), string) = fp(list(picture)).
parse_pictures(Fields, Kind) = Res :-
    (if obj_lookup(Fields, "pictures") = no then
        Res = fp_ok([])
     else if obj_lookup(Fields, "pictures") = yes(jarr(Items)) then
        parse_picture_items(Items, Kind) = Res
     else
        Res = fp_err(Kind ++ ": pictures must be an array")).

:- func parse_picture_items(list(json), string) = fp(list(picture)).
parse_picture_items([], _) = fp_ok([]).
parse_picture_items([Item | Rest], Kind) = Res :-
    ( parse_picture(Item) = fp_ok(P) ->
        ( parse_picture_items(Rest, Kind) = fp_ok(Tail) ->
            Res = fp_ok([P | Tail])
        ; parse_picture_items(Rest, Kind) = fp_err(E) ->
            Res = fp_err(E)
        ; Res = fp_err(Kind ++ ": bad picture array"))
    ; parse_picture(Item) = fp_err(E) -> Res = fp_err(E)
    ; Res = fp_err(Kind ++ ": bad picture")).

:- func parse_saved_file(json) = fp(saved_file).
parse_saved_file(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_opt_string(Fields, "blob", "saved_file") = fp_ok(Blob),
            get_int(Fields, "len", "saved_file") = fp_ok(Len),
            get_int(Fields, "mode", "saved_file") = fp_ok(Mode)
        then Res = fp_ok(saved_file(Blob, Len, Mode))
        else Res = fp_err("malformed saved_file"))
     else Res = fp_err("saved_file must be an object")).

:- func parse_opt_saved_file(list(pair(string, json)), string, string) = fp(maybe(saved_file)).
parse_opt_saved_file(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(V) then
        ( parse_saved_file(V) = fp_ok(F) -> Res = fp_ok(yes(F))
        ; parse_saved_file(V) = fp_err(E) -> Res = fp_err(E)
        ; Res = fp_err(Kind ++ ": bad saved_file"))
     else
        Res = fp_err(Kind ++ ": bad saved_file")).

:- func parse_change(json) = fp(change).
parse_change(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_string(Fields, "path", "change") = fp_ok(Path),
            parse_opt_saved_file(Fields, "before", "change") = fp_ok(Before),
            parse_opt_saved_file(Fields, "after", "change") = fp_ok(After),
            get_int(Fields, "added", "change") = fp_ok(Added),
            get_int(Fields, "removed", "change") = fp_ok(Removed),
            get_string(Fields, "patch", "change") = fp_ok(Patch)
        then Res = fp_ok(change(Path, Before, After, Added, Removed, Patch))
        else Res = fp_err("malformed change"))
     else Res = fp_err("change must be an object")).

:- func parse_change_items(list(pair(string, json)), string) = fp(list(change)).
parse_change_items(Fields, Kind) = Res :-
    (if obj_lookup(Fields, "files") = yes(jarr(Items)) then
        parse_change_list(Items, Kind) = Res
     else
        Res = fp_err(Kind ++ ": files must be an array")).

:- func parse_change_list(list(json), string) = fp(list(change)).
parse_change_list([], _) = fp_ok([]).
parse_change_list([Item | Rest], Kind) = Res :-
    ( parse_change(Item) = fp_ok(C) ->
        ( parse_change_list(Rest, Kind) = fp_ok(Tail) ->
            Res = fp_ok([C | Tail])
        ; parse_change_list(Rest, Kind) = fp_err(E) ->
            Res = fp_err(E)
        ; Res = fp_err(Kind ++ ": bad change array"))
    ; parse_change(Item) = fp_err(E) -> Res = fp_err(E)
    ; Res = fp_err(Kind ++ ": bad change")).

:- func parse_newest(json) = fp(newest).
parse_newest(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_int(Fields, "after", "newest") = fp_ok(After),
            get_int(Fields, "tokens", "newest") = fp_ok(Tokens)
        then Res = fp_ok(newest(After, Tokens))
        else Res = fp_err("malformed newest"))
     else Res = fp_err("newest must be an object")).

:- func parse_used(json) = fp(used).
parse_used(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_int(Fields, "user_us", "used") = fp_ok(UserUs),
            get_int(Fields, "system_us", "used") = fp_ok(SystemUs),
            get_opt_int(Fields, "peak_rss_bytes", "used") = fp_ok(Peak)
        then Res = fp_ok(used(UserUs, SystemUs, Peak))
        else Res = fp_err("malformed used"))
     else Res = fp_err("used must be an object")).

:- func parse_tool_call_function(json) = fp(tool_call_function).
parse_tool_call_function(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_string(Fields, "name", "tool_call_function") = fp_ok(Name),
            get_string(Fields, "arguments", "tool_call_function") = fp_ok(Args)
        then Res = fp_ok(tool_call_function(Name, Args))
        else Res = fp_err("malformed tool_call_function"))
     else Res = fp_err("tool_call_function must be an object")).

:- func parse_tool_call(json) = fp(tool_call).
parse_tool_call(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_string(Fields, "id", "tool_call") = fp_ok(Id),
            get_string(Fields, "type", "tool_call") = fp_ok(Type),
            obj_lookup(Fields, "function") = yes(FVal),
            parse_tool_call_function(FVal) = fp_ok(Func)
        then Res = fp_ok(tool_call(Id, Type, Func))
        else Res = fp_err("malformed tool_call"))
     else Res = fp_err("tool_call must be an object")).

:- func parse_tool_call_list(list(pair(string, json)), string) = fp(list(tool_call)).
parse_tool_call_list(Fields, Kind) = Res :-
    (if obj_lookup(Fields, "tool_calls") = yes(jarr(Items)) then
        parse_tool_call_items(Items, Kind) = Res
     else
        Res = fp_err(Kind ++ ": tool_calls must be an array")).

:- func parse_tool_call_items(list(json), string) = fp(list(tool_call)).
parse_tool_call_items([], _) = fp_ok([]).
parse_tool_call_items([Item | Rest], Kind) = Res :-
    ( parse_tool_call(Item) = fp_ok(C) ->
        ( parse_tool_call_items(Rest, Kind) = fp_ok(Tail) ->
            Res = fp_ok([C | Tail])
        ; parse_tool_call_items(Rest, Kind) = fp_err(E) ->
            Res = fp_err(E)
        ; Res = fp_err(Kind ++ ": bad tool_calls array"))
    ; parse_tool_call(Item) = fp_err(E) -> Res = fp_err(E)
    ; Res = fp_err(Kind ++ ": bad tool_call")).

:- func parse_billing_outcome(json, string) = fp(billing_outcome).
parse_billing_outcome(BillingValue, Kind) = Res :-
    (if BillingValue = jobj(Fields), get_string(Fields, "status", Kind) = fp_ok(Status) then
        (if Status = "settled" then
            (if get_pico(Fields, "cost_picos", Kind) = fp_ok(P) then
                Res = fp_ok(bo_settled(P))
             else
                Res = fp_err(Kind ++ ": settled cost_picos malformed"))
         else if Status = "verified_zero" then
            (if get_string(Fields, "reason", Kind) = fp_ok(Reason) then
                Res = fp_ok(bo_verified_zero(Reason))
             else
                Res = fp_err(Kind ++ ": verified_zero reason malformed"))
         else if Status = "not_metered" then
            Res = fp_ok(bo_not_metered)
         else if Status = "unknown" then
            (if get_string(Fields, "reason", Kind) = fp_ok(Reason),
                 get_opt_pico(Fields, "reported_cost_picos", Kind) = fp_ok(Reported) then
                Res = fp_ok(bo_unknown(Reason, Reported))
             else
                Res = fp_err(Kind ++ ": unknown billing outcome malformed"))
         else
            Res = fp_err(Kind ++ ": unknown billing status " ++ Status))
     else
        Res = fp_err(Kind ++ ": missing billing status")).

:- func parse_model_reply(list(pair(string, json)), string) = fp(model_reply).
parse_model_reply(Fields, Kind) = Res :-
    (if
        get_string(Fields, "status", Kind) = fp_ok(StatusStr),
        parse_reply_status(StatusStr) = fp_ok(Status),
        get_req_opt_int(Fields, "http_status", Kind) = fp_ok(Http),
        get_req_opt_string(Fields, "response_provider", Kind) = fp_ok(Provider),
        get_req_opt_string(Fields, "response_model", Kind) = fp_ok(Model),
        get_opt_string(Fields, "response_effort", Kind) = fp_ok(Effort),
        get_opt_string(Fields, "response_tier", Kind) = fp_ok(Tier),
        get_req_opt_string(Fields, "response_id", Kind) = fp_ok(ResponseId),
        get_req_opt_int(Fields, "prompt_tokens", Kind) = fp_ok(PromptTokens),
        get_req_opt_int(Fields, "cached_tokens", Kind) = fp_ok(CachedTokens),
        get_opt_int(Fields, "cache_write_tokens", Kind) = fp_ok(CacheWrite),
        get_req_opt_int(Fields, "completion_tokens", Kind) = fp_ok(Completion),
        get_req_opt_int(Fields, "reasoning_tokens", Kind) = fp_ok(Reasoning),
        obj_lookup(Fields, "billing") = yes(BillingVal),
        parse_billing_outcome(BillingVal, Kind) = fp_ok(Billing),
        get_string(Fields, "text", Kind) = fp_ok(Text),
        parse_tool_call_list(Fields, Kind) = fp_ok(Calls),
        get_opt_json_list(Fields, "items", Kind) = fp_ok(Items),
        get_opt_string(Fields, "request_id", Kind) = fp_ok(RequestId),
        get_opt_int(Fields, "again_in", Kind) = fp_ok(AgainIn),
        get_string(Fields, "raw", Kind) = fp_ok(Raw),
        get_req_opt_string(Fields, "error", Kind) = fp_ok(Error)
    then
        Res = fp_ok(model_reply(Status, Http, Provider, Model, Effort, Tier,
            ResponseId, PromptTokens, CachedTokens, CacheWrite, Completion,
            Reasoning, Billing, Text, Calls, Items, RequestId, AgainIn, Raw, Error))
    else
        Res = fp_err(Kind ++ ": malformed model reply")).

:- func get_opt_json_list(list(pair(string, json)), string, string) = fp(list(json)).
get_opt_json_list(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok([])
     else if obj_lookup(Fields, Key) = yes(jarr(Items)) then
        Res = fp_ok(Items)
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be an array")).

:- func parse_tool_result(list(pair(string, json)), string) = fp(tool_result).
parse_tool_result(Fields, Kind) = Res :-
    (if
        get_bool(Fields, "ran", Kind) = fp_ok(Ran),
        get_req_opt_string(Fields, "error", Kind) = fp_ok(Error),
        get_string(Fields, "content", Kind) = fp_ok(Content),
        parse_opt_used(Fields, Kind) = fp_ok(Used)
    then Res = fp_ok(tool_result(Ran, Error, Content, Used))
    else Res = fp_err(Kind ++ ": malformed tool result")).

:- func parse_opt_used(list(pair(string, json)), string) = fp(maybe(used)).
parse_opt_used(Fields, Kind) = Res :-
    (if obj_lookup(Fields, "used") = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "used") = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "used") = yes(V) then
        ( parse_used(V) = fp_ok(U) -> Res = fp_ok(yes(U))
        ; parse_used(V) = fp_err(E) -> Res = fp_err(E)
        ; Res = fp_err(Kind ++ ": bad used"))
     else
        Res = fp_err(Kind ++ ": bad used")).

:- func parse_search_ended(list(pair(string, json)), string) = fp(search_ended).
parse_search_ended(Fields, Kind) = Res :-
    (if
        get_bool(Fields, "sent", Kind) = fp_ok(Sent),
        get_opt_int(Fields, "http_status", Kind) = fp_ok(Http),
        get_opt_string(Fields, "search", Kind) = fp_ok(Search),
        get_opt_json(Fields, "counted", Kind) = fp_ok(Counted),
        get_opt_string(Fields, "error", Kind) = fp_ok(Error)
    then Res = fp_ok(search_ended(Sent, Http, Search, Counted, Error))
    else Res = fp_err(Kind ++ ": malformed search outcome")).

:- func get_opt_json(list(pair(string, json)), string, string) = fp(maybe(json)).
get_opt_json(Fields, Key, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, Key) = yes(V) then
        Res = fp_ok(yes(V))
     else
        Res = fp_err(Kind ++ ": bad field " ++ Key)).

:- func parse_outcome(json, string) = fp(outcome).
parse_outcome(OutcomeValue, Kind) = Res :-
    (if OutcomeValue = jobj(Fields), get_string(Fields, "outcome", Kind) = fp_ok(Tag) then
        (if Tag = "model" then
            (if parse_model_reply(Fields, Kind) = fp_ok(R) then
                Res = fp_ok(out_model(R))
             else
                Res = fp_err(Kind ++ ": malformed model outcome"))
         else if Tag = "tool" then
            (if parse_tool_result(Fields, Kind) = fp_ok(R) then
                Res = fp_ok(out_tool(R))
             else
                Res = fp_err(Kind ++ ": malformed tool outcome"))
         else if Tag = "search" then
            (if parse_search_ended(Fields, Kind) = fp_ok(R) then
                Res = fp_ok(out_search(R))
             else
                Res = fp_err(Kind ++ ": malformed search outcome"))
         else if Tag = "renewal" then
            (if get_bool(Fields, "sent", Kind) = fp_ok(Sent),
                 get_req_opt_string(Fields, "error", Kind) = fp_ok(Error) then
                Res = fp_ok(out_renewal(Sent, Error))
             else
                Res = fp_err(Kind ++ ": malformed renewal outcome"))
         else
            Res = fp_err(Kind ++ ": unknown outcome " ++ Tag))
     else
        Res = fp_err(Kind ++ ": missing outcome")).

:- func parse_price_config(json) = fp(price_config).
parse_price_config(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_string(Fields, "input_usd", "price") = fp_ok(Input),
            get_opt_string(Fields, "cached_input_usd", "price") = fp_ok(Cached),
            get_opt_string(Fields, "cache_write_usd", "price") = fp_ok(CacheWrite),
            get_string(Fields, "output_usd", "price") = fp_ok(Output),
            get_opt_string(Fields, "request_usd", "price") = fp_ok(Request),
            parse_conditional_list(Fields, "price") = fp_ok(Conditional),
            get_opt_string(Fields, "also", "price") = fp_ok(Also),
            get_string(Fields, "checked_on", "price") = fp_ok(Checked)
        then
            Res = fp_ok(price_config(Input, Cached, CacheWrite, Output, Request,
                Conditional, Also, Checked))
        else
            Res = fp_err("malformed price config"))
     else Res = fp_err("price config must be an object")).

:- func parse_conditional_list(list(pair(string, json)), string) = fp(list(conditional_price)).
parse_conditional_list(Fields, Kind) = Res :-
    (if obj_lookup(Fields, "conditional") = no then
        Res = fp_ok([])
     else if obj_lookup(Fields, "conditional") = yes(jarr(Items)) then
        parse_conditional_items(Items, Kind) = Res
     else
        Res = fp_err(Kind ++ ": conditional must be an array")).

:- func parse_conditional_items(list(json), string) = fp(list(conditional_price)).
parse_conditional_items([], _) = fp_ok([]).
parse_conditional_items([Item | Rest], Kind) = Res :-
    ( parse_conditional_item(Item) = fp_ok(C) ->
        ( parse_conditional_items(Rest, Kind) = fp_ok(Tail) ->
            Res = fp_ok([C | Tail])
        ; parse_conditional_items(Rest, Kind) = fp_err(E) ->
            Res = fp_err(E)
        ; Res = fp_err(Kind ++ ": bad conditional array"))
    ; parse_conditional_item(Item) = fp_err(E) -> Res = fp_err(E)
    ; Res = fp_err(Kind ++ ": bad conditional")).

:- func parse_conditional_item(json) = fp(conditional_price).
parse_conditional_item(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_opt_int(Fields, "above_tokens", "conditional") = fp_ok(Above),
            get_string_list(Fields, "days", [], "conditional") = fp_ok(Days),
            get_pairs(Fields, "hours", "conditional") = fp_ok(Hours),
            get_opt_string(Fields, "input_usd", "conditional") = fp_ok(Input),
            get_opt_string(Fields, "cached_input_usd", "conditional") = fp_ok(Cached),
            get_opt_string(Fields, "cache_write_usd", "conditional") = fp_ok(CacheWrite),
            get_opt_string(Fields, "output_usd", "conditional") = fp_ok(Output)
        then
            Res = fp_ok(conditional_price(Above, Days, Hours, Input, Cached, CacheWrite, Output))
        else
            Res = fp_err("malformed conditional price"))
     else Res = fp_err("conditional price must be an object")).

:- func parse_model_request(list(pair(string, json)), string) = fp(model_request).
parse_model_request(Fields, Kind) = Res :-
    (if
        parse_api_default(Fields, Kind) = fp_ok(Api),
        get_string(Fields, "base_url", Kind) = fp_ok(BaseUrl),
        get_opt_string(Fields, "billing", Kind) = fp_ok(BillingStr),
        parse_opt_billing(BillingStr) = fp_ok(Billing),
        get_req_opt_string(Fields, "system", Kind) = fp_ok(System),
        get_json_required(Fields, "params", Kind) = fp_ok(Params),
        get_string(Fields, "request_sha256", Kind) = fp_ok(Sha),
        parse_opt_price(Fields, Kind) = fp_ok(Price),
        get_pico(Fields, "reserved", Kind) = fp_ok(Reserved)
    then
        Res = fp_ok(model_request(Api, BaseUrl, Billing, System, Params, Sha, Price, Reserved))
    else
        Res = fp_err(Kind ++ ": malformed model request")).

:- func parse_api_default(list(pair(string, json)), string) = fp(api).
parse_api_default(Fields, Kind) = Res :-
    (if obj_lookup(Fields, "api") = no then
        Res = fp_ok(api_chat)
     else if obj_lookup(Fields, "api") = yes(jstr(S)) then
        ( parse_api(S) = fp_ok(A) -> Res = fp_ok(A)
        ; parse_api(S) = fp_err(E) -> Res = fp_err(E)
        ; Res = fp_err(Kind ++ ": bad api"))
     else
        Res = fp_err(Kind ++ ": api must be a string")).

:- func parse_opt_price(list(pair(string, json)), string) = fp(maybe(price_config)).
parse_opt_price(Fields, Kind) = Res :-
    (if obj_lookup(Fields, "price") = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "price") = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "price") = yes(V) then
        ( parse_price_config(V) = fp_ok(P) -> Res = fp_ok(yes(P))
        ; parse_price_config(V) = fp_err(E) -> Res = fp_err(E)
        ; Res = fp_err(Kind ++ ": bad price"))
     else
        Res = fp_err(Kind ++ ": bad price")).

:- func parse_search_sent(list(pair(string, json)), string) = fp(search_sent).
parse_search_sent(Fields, Kind) = Res :-
    (if
        get_string(Fields, "by", Kind) = fp_ok(By),
        get_string(Fields, "url", Kind) = fp_ok(Url),
        get_json_required(Fields, "body", Kind) = fp_ok(Body),
        get_string(Fields, "price_usd", Kind) = fp_ok(Price)
    then Res = fp_ok(search_sent(By, Url, Body, Price))
    else Res = fp_err(Kind ++ ": malformed search request")).

:- func parse_effect(json, string) = fp(effect).
parse_effect(EffectValue, Kind) = Res :-
    (if EffectValue = jobj(Fields), get_string(Fields, "effect", Kind) = fp_ok(Tag) then
        (if Tag = "model" then
            (if parse_model_request(Fields, Kind) = fp_ok(M) then
                Res = fp_ok(eff_model(M))
             else
                Res = fp_err(Kind ++ ": malformed model effect"))
         else if Tag = "tool" then
            (if parse_tool_call_object(Fields, Kind) = fp_ok(C) then
                Res = fp_ok(eff_tool(C))
             else
                Res = fp_err(Kind ++ ": malformed tool effect"))
         else if Tag = "search" then
            (if parse_search_sent(Fields, Kind) = fp_ok(S) then
                Res = fp_ok(eff_search(S))
             else
                Res = fp_err(Kind ++ ": malformed search effect"))
         else if Tag = "renewal" then
            (if get_string(Fields, "url", Kind) = fp_ok(Url) then
                Res = fp_ok(eff_renewal(Url))
             else
                Res = fp_err(Kind ++ ": malformed renewal effect"))
         else
            Res = fp_err(Kind ++ ": unknown effect " ++ Tag))
     else
        Res = fp_err(Kind ++ ": missing effect")).

:- func parse_tool_call_object(list(pair(string, json)), string) = fp(tool_call).
parse_tool_call_object(Fields, Kind) = Res :-
    (if
        get_string(Fields, "id", Kind) = fp_ok(Id),
        get_string(Fields, "type", Kind) = fp_ok(Type),
        obj_lookup(Fields, "function") = yes(FVal),
        parse_tool_call_function(FVal) = fp_ok(Func)
    then Res = fp_ok(tool_call(Id, Type, Func))
    else Res = fp_err(Kind ++ ": malformed tool call")).

:- func parse_spend(json) = fp(spend).
parse_spend(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_pico(Fields, "settled", "spend") = fp_ok(Settled),
            get_int(Fields, "unknown", "spend") = fp_ok(Unknown),
            get_int(Fields, "under_way", "spend") = fp_ok(UnderWay),
            get_int(Fields, "searches", "spend") = fp_ok(Searches),
            get_pico(Fields, "searched", "spend") = fp_ok(Searched),
            get_pico(Fields, "largest", "spend") = fp_ok(Largest)
        then Res = fp_ok(spend(Settled, Unknown, UnderWay, Searches, Searched, Largest))
        else Res = fp_err("malformed spend"))
     else Res = fp_err("spend must be an object")).

:- func parse_fork_origin(json) = fp(fork_origin).
parse_fork_origin(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_string(Fields, "thread", "origin") = fp_ok(Thread),
            get_int(Fields, "records", "origin") = fp_ok(Records),
            parse_opt_spend(Fields) = fp_ok(NotCopied)
        then Res = fp_ok(fork_origin(Thread, Records, NotCopied))
        else Res = fp_err("malformed origin"))
     else Res = fp_err("origin must be an object")).

:- func parse_opt_spend(list(pair(string, json))) = fp(maybe(spend)).
parse_opt_spend(Fields) = Res :-
    (if obj_lookup(Fields, "not_copied") = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "not_copied") = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "not_copied") = yes(V) then
        ( parse_spend(V) = fp_ok(S) -> Res = fp_ok(yes(S))
        ; parse_spend(V) = fp_err(E) -> Res = fp_err(E)
        ; Res = fp_err("bad not_copied spend"))
     else
        Res = fp_err("bad not_copied spend")).

:- func parse_search_service(json) = fp(search_service).
parse_search_service(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_string_list_default_name(Fields) = fp_ok(Name),
            get_string(Fields, "service", "search_service") = fp_ok(Service),
            get_string(Fields, "url", "search_service") = fp_ok(Url),
            get_string(Fields, "mode", "search_service") = fp_ok(Mode),
            get_string(Fields, "credential_file", "search_service") = fp_ok(Cred),
            get_string(Fields, "price_usd", "search_service") = fp_ok(Price),
            get_string(Fields, "checked_on", "search_service") = fp_ok(Checked)
        then
            (if Service = "parallel" then
                Res = fp_ok(search_service(Name, Service, Url, Mode, Cred, Price, Checked))
             else
                Res = fp_err("unknown search service: " ++ Service))
        else Res = fp_err("malformed search service"))
     else Res = fp_err("search service must be an object")).

:- func get_string_list_default_name(list(pair(string, json))) = fp(string).
get_string_list_default_name(Fields) = Res :-
    (if obj_lookup(Fields, "name") = no then
        Res = fp_ok("")
     else if obj_lookup(Fields, "name") = yes(jstr(S)) then
        Res = fp_ok(S)
     else
        Res = fp_err("search service name must be a string")).

:- func parse_opt_search_service(list(pair(string, json)), string) = fp(maybe(search_service)).
parse_opt_search_service(Fields, Kind) = Res :-
    (if obj_lookup(Fields, "search") = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "search") = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "search") = yes(V) then
        ( parse_search_service(V) = fp_ok(S) -> Res = fp_ok(yes(S))
        ; parse_search_service(V) = fp_err(E) -> Res = fp_err(E)
        ; Res = fp_err(Kind ++ ": bad search service"))
     else
        Res = fp_err(Kind ++ ": bad search service")).

:- func parse_role_origin(json) = fp(role_origin).
parse_role_origin(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_string(Fields, "from", "role_origin") = fp_ok(FromStr),
            parse_from(FromStr) = fp_ok(From),
            get_string(Fields, "like", "role_origin") = fp_ok(Like)
        then Res = fp_ok(role_origin(From, Like))
        else Res = fp_err("malformed role origin"))
     else Res = fp_err("role origin must be an object")).

:- func parse_opt_role_origin(list(pair(string, json)), string) = fp(maybe(role_origin)).
parse_opt_role_origin(Fields, Kind) = Res :-
    (if obj_lookup(Fields, "origin") = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "origin") = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "origin") = yes(V) then
        ( parse_role_origin(V) = fp_ok(O) -> Res = fp_ok(yes(O))
        ; parse_role_origin(V) = fp_err(E) -> Res = fp_err(E)
        ; Res = fp_err(Kind ++ ": bad role origin"))
     else
        Res = fp_err(Kind ++ ": bad role origin")).

:- func parse_route(json) = fp(route).
parse_route(Value) = Res :-
    (if Value = jobj(Fields) then
        (if
            get_string(Fields, "name", "route") = fp_ok(Name),
            get_string(Fields, "base_url", "route") = fp_ok(BaseUrl),
            get_string(Fields, "model", "route") = fp_ok(Model),
            get_string(Fields, "billing", "route") = fp_ok(BillingStr),
            parse_billing(BillingStr) = fp_ok(Billing),
            get_string_list(Fields, "providers", [], "route") = fp_ok(Providers),
            get_opt_string(Fields, "effort", "route") = fp_ok(Effort),
            get_bool_default(Fields, "effort_pinned", no, "route") = fp_ok(Pinned),
            get_opt_string(Fields, "tier", "route") = fp_ok(Tier),
            get_opt_string(Fields, "key_file", "route") = fp_ok(KeyFile),
            get_opt_string(Fields, "only_from", "route") = fp_ok(OnlyFrom),
            get_opt_string(Fields, "only_as", "route") = fp_ok(OnlyAs),
            parse_opt_settings(Fields) = fp_ok(Settings)
        then
            Res = fp_ok(route(Name, BaseUrl, Model, Billing, Providers, Effort,
                Pinned, Tier, KeyFile, OnlyFrom, OnlyAs, Settings))
        else Res = fp_err("malformed route"))
     else Res = fp_err("route must be an object")).

:- func parse_opt_settings(list(pair(string, json))) = fp(maybe(json)).
parse_opt_settings(Fields) = Res :-
    (if obj_lookup(Fields, "settings") = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "settings") = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "settings") = yes(V), V = jobj(_) then
        Res = fp_ok(yes(V))
     else
        Res = fp_err("route settings must be an object or null")).

:- func parse_open(list(pair(string, json))) = fp(record).
parse_open(Fields) = Res :-
    (if
        get_string(Fields, "thread", "open") = fp_ok(Thread),
        get_int(Fields, "renderer", "open") = fp_ok(Renderer),
        get_int(Fields, "unix_ms", "open") = fp_ok(UnixMs),
        get_opt_string(Fields, "role", "open") = fp_ok(Role),
        get_opt_string(Fields, "version", "open") = fp_ok(Version),
        parse_opt_fork(Fields) = fp_ok(Forked)
    then Res = fp_ok(rec_open(open_rec(Thread, Renderer, UnixMs, Role, Version, Forked)))
    else Res = fp_err("open: missing or malformed field")).

:- func parse_opt_fork(list(pair(string, json))) = fp(maybe(fork_origin)).
parse_opt_fork(Fields) = Res :-
    (if obj_lookup(Fields, "forked_from") = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "forked_from") = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "forked_from") = yes(V) then
        ( parse_fork_origin(V) = fp_ok(O) -> Res = fp_ok(yes(O))
        ; parse_fork_origin(V) = fp_err(E) -> Res = fp_err(E)
        ; Res = fp_err("open: bad forked_from"))
     else Res = fp_err("open: bad forked_from")).

:- func parse_terms(list(pair(string, json))) = fp(record).
parse_terms(Fields) = Res :-
    (if
        get_string(Fields, "folder", "terms") = fp_ok(Folder),
        get_opt_string(Fields, "system", "terms") = fp_ok(System),
        get_opt_string(Fields, "tool_guidance", "terms") = fp_ok(Guidance),
        get_string_list(Fields, "reads", [], "terms") = fp_ok(Reads),
        get_string_list(Fields, "writes", [], "terms") = fp_ok(Writes),
        get_bool_default(Fields, "web", no, "terms") = fp_ok(Web),
        parse_opt_search_service(Fields, "terms") = fp_ok(Search),
        get_opt_string(Fields, "delegation", "terms") = fp_ok(DelegStr),
        parse_opt_delegation(DelegStr) = fp_ok(Delegation),
        get_bool_default(Fields, "delegation_pinned", no, "terms") = fp_ok(DelegPinned),
        get_string_list(Fields, "mcp", [], "terms") = fp_ok(Mcp),
        get_string_list(Fields, "tools", [], "terms") = fp_ok(Tools),
        parse_opt_role_origin(Fields, "terms") = fp_ok(Origin),
        get_opt_string(Fields, "view_notice", "terms") = fp_ok(ViewNotice),
        obj_lookup(Fields, "route") = yes(RouteVal),
        parse_route(RouteVal) = fp_ok(Route)
    then
        Res = fp_ok(rec_terms(terms(Folder, System, Guidance, Reads, Writes,
            Web, Search, Delegation, DelegPinned, Mcp, Tools, Origin,
            ViewNotice, Route)))
    else Res = fp_err("terms: missing or malformed field")).

:- func parse_say(list(pair(string, json))) = fp(record).
parse_say(Fields) = Res :-
    (if
        get_string(Fields, "text", "say") = fp_ok(Text),
        get_opt_string(Fields, "by", "say") = fp_ok(ByStr),
        parse_opt_speaker(ByStr) = fp_ok(By),
        get_opt_string(Fields, "piped", "say") = fp_ok(Piped),
        parse_pictures(Fields, "say") = fp_ok(Pictures),
        get_opt_string(Fields, "note", "say") = fp_ok(Note),
        get_string_list(Fields, "with", [], "say") = fp_ok(With),
        get_string_list(Fields, "offers", [], "say") = fp_ok(Offers),
        get_opt_int(Fields, "after", "say") = fp_ok(After)
    then
        Res = fp_ok(rec_say(say_rec(Text, By, Piped, Pictures, Note, With, Offers, After)))
    else Res = fp_err("say: missing or malformed field")).

:- func parse_intent(list(pair(string, json))) = fp(record).
parse_intent(Fields) = Res :-
    (if
        get_string(Fields, "id", "intent") = fp_ok(Id),
        obj_lookup(Fields, "effect") = yes(EffectVal),
        parse_effect(EffectVal, "intent") = fp_ok(Effect)
    then Res = fp_ok(rec_intent(intent_rec(Id, Effect)))
    else Res = fp_err("intent: missing or malformed field")).

:- func parse_receipt(list(pair(string, json))) = fp(record).
parse_receipt(Fields) = Res :-
    (if
        get_string(Fields, "id", "receipt") = fp_ok(Id),
        get_int(Fields, "duration_ms", "receipt") = fp_ok(Ms),
        obj_lookup(Fields, "outcome") = yes(OutcomeVal),
        parse_outcome(OutcomeVal, "receipt") = fp_ok(Outcome)
    then Res = fp_ok(rec_receipt(receipt_rec(Id, Ms, Outcome)))
    else Res = fp_err("receipt: missing or malformed field")).

:- func parse_not_copied(list(pair(string, json))) = fp(record).
parse_not_copied(Fields) = Res :-
    (if
        get_int(Fields, "files", "not_copied") = fp_ok(Files),
        get_int(Fields, "bytes", "not_copied") = fp_ok(Bytes)
    then Res = fp_ok(rec_not_copied(not_copied_rec(Files, Bytes)))
    else Res = fp_err("not_copied: missing or malformed field")).

:- func parse_changed(list(pair(string, json))) = fp(record).
parse_changed(Fields) = Res :-
    (if
        get_string(Fields, "id", "changed") = fp_ok(Id),
        parse_change_items(Fields, "changed") = fp_ok(Files),
        get_opt_string(Fields, "doubt", "changed") = fp_ok(Doubt),
        get_string_list(Fields, "ignored", [], "changed") = fp_ok(Ignored),
        get_string_list(Fields, "lost", [], "changed") = fp_ok(Lost)
    then Res = fp_ok(rec_changed(changed_rec(Id, Files, Doubt, Ignored, Lost)))
    else Res = fp_err("changed: missing or malformed field")).

:- func parse_page(list(pair(string, json))) = fp(record).
parse_page(Fields) = Res :-
    (if
        get_string(Fields, "id", "page") = fp_ok(Id),
        get_int(Fields, "number", "page") = fp_ok(Number),
        get_req_string_list(Fields, "way", "page") = fp_ok(Way),
        get_int(Fields, "read_at", "page") = fp_ok(ReadAt),
        get_bool_default(Fields, "shared", no, "page") = fp_ok(Shared),
        get_string(Fields, "sha256", "page") = fp_ok(Sha),
        get_int(Fields, "bytes", "page") = fp_ok(Bytes),
        get_int_default(Fields, "hidden", 0, "page") = fp_ok(Hidden),
        get_opt_string(Fields, "dated", "page") = fp_ok(Dated),
        get_opt_string(Fields, "title", "page") = fp_ok(Title),
        get_string(Fields, "text", "page") = fp_ok(Text),
        get_string_list(Fields, "links", [], "page") = fp_ok(Links)
    then
        Res = fp_ok(rec_page(page_rec(Id, Number, Way, ReadAt, Shared, Sha,
            Bytes, Hidden, Dated, Title, Text, Links)))
    else Res = fp_err("page: missing or malformed field")).

:- func get_int_default(list(pair(string, json)), string, int, string) = fp(int).
get_int_default(Fields, Key, Default, Kind) = Res :-
    (if obj_lookup(Fields, Key) = no then
        Res = fp_ok(Default)
     else if obj_lookup(Fields, Key) = yes(V), parse_json_uint(V) = yes(N) then
        Res = fp_ok(N)
     else
        Res = fp_err(Kind ++ ": field " ++ Key ++ " must be a non-negative integer")).

:- func parse_search(list(pair(string, json))) = fp(record).
parse_search(Fields) = Res :-
    (if
        get_string(Fields, "id", "search") = fp_ok(Id),
        get_int(Fields, "number", "search") = fp_ok(Number),
        get_string(Fields, "by", "search") = fp_ok(By),
        get_req_string_list(Fields, "queries", "search") = fp_ok(Queries),
        get_opt_string(Fields, "goal", "search") = fp_ok(Goal),
        get_int(Fields, "asked_at", "search") = fp_ok(AskedAt),
        get_bool_default(Fields, "shared", no, "search") = fp_ok(Shared),
        get_int(Fields, "pages", "search") = fp_ok(Pages),
        get_string(Fields, "text", "search") = fp_ok(Text),
        get_string_list(Fields, "links", [], "search") = fp_ok(Links)
    then
        Res = fp_ok(rec_search(search_rec(Id, Number, By, Queries, Goal,
            AskedAt, Shared, Pages, Text, Links)))
    else Res = fp_err("search: missing or malformed field")).

:- func parse_undone(list(pair(string, json))) = fp(record).
parse_undone(Fields) = Res :-
    (if
        get_req_string_list(Fields, "files", "undone") = fp_ok(Files),
        get_string(Fields, "asked", "undone") = fp_ok(Asked),
        get_req_string_list(Fields, "commands", "undone") = fp_ok(Commands)
    then Res = fp_ok(rec_undone(undone_rec(Files, Asked, Commands)))
    else Res = fp_err("undone: missing or malformed field")).

:- func parse_shortened(list(pair(string, json))) = fp(record).
parse_shortened(Fields) = Res :-
    (if parse_opt_newest(Fields) = fp_ok(Kept) then
        Res = fp_ok(rec_shortened(shortened_rec(Kept)))
     else
        Res = fp_err("shortened: malformed kept")).

:- func parse_opt_newest(list(pair(string, json))) = fp(maybe(newest)).
parse_opt_newest(Fields) = Res :-
    (if obj_lookup(Fields, "kept") = no then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "kept") = yes(jnull) then
        Res = fp_ok(no)
     else if obj_lookup(Fields, "kept") = yes(V) then
        ( parse_newest(V) = fp_ok(N) -> Res = fp_ok(yes(N))
        ; parse_newest(V) = fp_err(E) -> Res = fp_err(E)
        ; Res = fp_err("bad kept"))
     else Res = fp_err("bad kept")).

:- func parse_end(list(pair(string, json))) = fp(record).
parse_end(Fields) = Res :-
    (if
        get_string(Fields, "why", "end") = fp_ok(WhyStr),
        parse_why(WhyStr) = fp_ok(Why),
        get_string(Fields, "detail", "end") = fp_ok(Detail)
    then Res = fp_ok(rec_end(end_rec(Why, Detail)))
    else Res = fp_err("end: missing or malformed field")).

:- func parse_ask(list(pair(string, json))) = fp(record).
parse_ask(Fields) = Res :-
    (if
        get_string(Fields, "id", "ask") = fp_ok(Id),
        get_string(Fields, "ask_kind", "ask") = fp_ok(KindStr),
        parse_ask_kind(KindStr) = fp_ok(Kind),
        get_string(Fields, "title", "ask") = fp_ok(Title),
        get_pairs(Fields, "facts", "ask") = fp_ok(Facts),
        get_pairs(Fields, "choices", "ask") = fp_ok(Choices),
        get_string(Fields, "waits", "ask") = fp_ok(Wait),
        get_opt_string(Fields, "tool_intent_id", "ask") = fp_ok(ToolIntent)
    then
        Res = fp_ok(rec_ask(ask_rec(Id, Kind, Title, Facts, Choices, Wait, ToolIntent)))
    else Res = fp_err("ask: missing or malformed field")).

:- func parse_answer(list(pair(string, json))) = fp(record).
parse_answer(Fields) = Res :-
    (if
        get_string(Fields, "id", "answer") = fp_ok(Id),
        get_opt_int(Fields, "choice", "answer") = fp_ok(Choice),
        get_string(Fields, "text", "answer") = fp_ok(Text),
        get_opt_string(Fields, "granted", "answer") = fp_ok(Granted)
    then Res = fp_ok(rec_answer(answer_rec(Id, Choice, Text, Granted)))
    else Res = fp_err("answer: missing or malformed field")).

:- func parse_withdraw(list(pair(string, json))) = fp(record).
parse_withdraw(Fields) = Res :-
    (if
        get_string(Fields, "id", "withdraw") = fp_ok(Id),
        get_string(Fields, "why", "withdraw") = fp_ok(Why)
    then Res = fp_ok(rec_withdraw(withdraw_rec(Id, Why)))
    else Res = fp_err("withdraw: missing or malformed field")).

:- func parse_by_kind(string, list(pair(string, json))) = fp(record).
parse_by_kind(Kind, Fields) = Res :-
    (if Kind = "open" then parse_open(Fields) = Res
     else if Kind = "terms" then parse_terms(Fields) = Res
     else if Kind = "say" then parse_say(Fields) = Res
     else if Kind = "intent" then parse_intent(Fields) = Res
     else if Kind = "receipt" then parse_receipt(Fields) = Res
     else if Kind = "not_copied" then parse_not_copied(Fields) = Res
     else if Kind = "changed" then parse_changed(Fields) = Res
     else if Kind = "page" then parse_page(Fields) = Res
     else if Kind = "search" then parse_search(Fields) = Res
     else if Kind = "undone" then parse_undone(Fields) = Res
     else if Kind = "shortened" then parse_shortened(Fields) = Res
     else if Kind = "end" then parse_end(Fields) = Res
     else if Kind = "ask" then parse_ask(Fields) = Res
     else if Kind = "answer" then parse_answer(Fields) = Res
     else if Kind = "withdraw" then parse_withdraw(Fields) = Res
     else Res = fp_err("unknown record kind: " ++ Kind)).

parse_record(Value) = Res :-
    (if Value = jobj(Fields) then
        (if obj_lookup(Fields, "kind") = yes(jstr(Kind)) then
            ( parse_by_kind(Kind, Fields) = fp_ok(Rec) ->
                Res = record_ok(Rec)
            ; parse_by_kind(Kind, Fields) = fp_err(Msg) ->
                (if string.remove_prefix(Msg, "unknown record kind:", _) then
                    Res = record_error(record_unknown_kind(Kind))
                 else
                    Res = record_error(record_field(Kind, Msg)))
            ; Res = record_error(record_field(Kind, "bad record"))
            )
         else if obj_lookup(Fields, "kind") = no then
            Res = record_error(record_missing_kind)
         else
            Res = record_error(record_bad_kind("kind must be a string")))
     else
        Res = record_error(record_not_object)).

record_error_message(record_not_object) = "record is not an object".
record_error_message(record_missing_kind) = "record has no kind field".
record_error_message(record_bad_kind(Why)) = "bad record kind: " ++ Why.
record_error_message(record_unknown_kind(Kind)) = "unknown record kind: " ++ Kind.
record_error_message(record_field(Kind, Why)) =
    "record " ++ Kind ++ ": " ++ Why.

% ---------------------------------------------------------------------------
% Derived helpers

search_service_recipient(search_service(_, _, Url, Mode, _, _, _)) =
    "Parallel (" ++ config_host(Url) ++ ", " ++ Mode ++ ")".

:- func list_nth_or(list(string), int, string) = string.
list_nth_or([], _, Default) = Default.
list_nth_or([H | T], N, Default) = Res :-
    (if N = 0 then Res = H
     else if N > 0 then Res = list_nth_or(T, N - 1, Default)
     else Res = Default).

:- func config_host(string) = string.
config_host(Url) = Res :-
    Parts = string.split_at_char('/', Url),
    HostPart = list_nth_or(Parts, 2, ""),
    BeforePort = head_split_colon(string.to_char_list(HostPart)),
    Trimmed = string.from_char_list(list.reverse(trim_trailing_dots(list.reverse(BeforePort)))),
    Res = ascii_lower(Trimmed).

:- func head_split_colon(list(char)) = list(char).
head_split_colon([]) = [].
head_split_colon([C | Rest]) = Res :-
    (if char.to_int(C) = 58 then Res = [] else Res = [C | head_split_colon(Rest)]).

:- func trim_trailing_dots(list(char)) = list(char).
trim_trailing_dots(RevChars) = Res :-
    (if RevChars = ['.' | Rest] then Res = trim_trailing_dots(Rest) else Res = RevChars).

route_provider(route(_, BaseUrl, _, _, Providers, _, _, _, _, _, _, _)) = Res :-
    Parts = string.split_at_char('/', BaseUrl),
    Host = list_nth_or(Parts, 2, BaseUrl),
    (if Providers = [] then
        Res = Host
     else
        Res = string.append_list(join_with_commas(Providers)) ++ " at " ++ Host).

:- func join_with_commas(list(string)) = list(string).
join_with_commas(Items) = Res :-
    (if Items = [] then Res = []
     else if Items = [S] then Res = [S]
     else if Items = [S | Rest] then Res = [S ++ ", " | join_with_commas(Rest)]
     else Res = []).

route_brief(Route) = Res :-
    Route = route(_, BaseUrl, Model, Billing, _, Effort, Pinned, Tier, _, _, _, _),
    EffortParts = (if Effort = yes(E) then
        ["effort " ++ E ++ (if Pinned = yes then ", pinned" else "")]
     else []),
    TierParts = (if Tier = yes(T) then [T ++ " tier"] else []),
    BillingPart = (if Billing = billing_subscription then
        first_plan_part(BaseUrl)
     else if Billing = billing_metered then
        route_provider(Route) ++ ", metered"
     else
        "on this computer"),
    All = [Model | EffortParts] ++ TierParts ++ [BillingPart],
    Res = join_with_dot(All).

:- func first_plan_part(string) = string.
first_plan_part(BaseUrl) = Res :-
    Plan = (if BaseUrl = "https://api.anthropic.com" then
        "your Claude plan, through Claude Code"
     else
        "your ChatGPT plan"),
    Res = head_split_comma(Plan).

:- func head_split_comma(string) = string.
head_split_comma(S) = string.from_char_list(head_split_comma_chars(string.to_char_list(S))).

:- func head_split_comma_chars(list(char)) = list(char).
head_split_comma_chars([]) = [].
head_split_comma_chars([C | Rest]) = Res :-
    (if char.to_int(C) = 44 then Res = [] else Res = [C | head_split_comma_chars(Rest)]).

:- func join_with_dot(list(string)) = string.
join_with_dot(Items) = Res :-
    (if Items = [] then Res = ""
     else if Items = [S] then Res = S
     else if Items = [S | Rest] then
        (if Rest = [] then Res = S else Res = S ++ middle_dot ++ join_with_dot(Rest))
     else Res = "").

:- func middle_dot = string.
middle_dot = string.from_char_list([char.det_from_int(32), char.det_from_int(183),
    char.det_from_int(32)]).

picture_bytes(picture(_, _, Data)) = Res :-
    Trimmed = drop_trailing_eq(string.to_char_list(Data)),
    Res = (string.length(string.from_char_list(Trimmed)) * 3) / 4.

:- func drop_trailing_eq(list(char)) = list(char).
drop_trailing_eq(Chars) = drop_trailing_eq_rev(list.reverse(Chars)).

:- func drop_trailing_eq_rev(list(char)) = list(char).
drop_trailing_eq_rev(Chars) = list.reverse(drop_eq_chars(Chars)).

:- func drop_eq_chars(list(char)) = list(char).
drop_eq_chars([]) = [].
drop_eq_chars([C | Rest]) = Res :-
    (if char.to_int(C) = 61 then Res = drop_eq_chars(Rest) else Res = [C | Rest]).

used_cpu_ms(used(UserUs, SystemUs, _)) = (UserUs + SystemUs) / 1000.

model_request_may_cost(model_request(Api, _, _, _, _, _, _, _)) =
    (if Api = api_chat then yes else no).

api_of_model_request(model_request(Api, _, _, _, _, _, _, _)) = Api.
