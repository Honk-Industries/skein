% SKIPC1 line protocol and JSON value representation.
%
% The parser is pure.  Strings are stored as the decoded UTF-8 byte sequence;
% numbers are kept as their raw decimal text so that no floating point value is
% ever introduced.  Objects preserve source order and duplicate keys; lookup
% returns the last occurrence, matching serde_json's map insertion behaviour.

:- module ipc.

:- interface.

:- import_module bool.
:- import_module list.
:- import_module maybe.
:- import_module pair.

:- type json
    --->    jnull
    ;       jbool(bool)
    ;       jnum(string)
    ;       jstr(string)
    ;       jarr(list(json))
    ;       jobj(list(pair(string, json))).

:- type ipc_tail
    --->    tail_clean
    ;       tail_torn
    ;       tail_corrupt.

:- type ipc_frame
    --->    ipc_frame(
                frame_seq :: int,
                frame_at :: maybe(int),
                frame_sha :: string,
                frame_value :: json
            ).

:- type ipc_tail_info
    --->    ipc_tail_info(
                tail_state :: ipc_tail,
                tail_offset :: int,
                tail_detail :: string
            ).

:- type ipc_stream
    --->    ipc_stream(
                stream_frames :: list(ipc_frame),
                stream_tail :: maybe(ipc_tail_info),
                stream_failure :: maybe(string)
            ).

:- type ipc_error
    --->    ipc_missing_magic
    ;       ipc_bad_magic(int, string)
    ;       ipc_unterminated_line
    ;       ipc_empty_line(int)
    ;       ipc_bad_message(int, string)
    ;       ipc_bad_frame(int, string)
    ;       ipc_bad_tail(int, string)
    ;       ipc_bad_error(int, string)
    ;       ipc_bad_hex(int, string)
    ;       ipc_bad_value(int, string)
    ;       ipc_bad_decimal(int, string)
    ;       ipc_missing_tail
    ;       ipc_missing_end
    ;       ipc_message_after_end(int)
    ;       ipc_message_after_error(int).

:- type ipc_result
    --->    ipc_ok(ipc_stream)
    ;       ipc_bad(ipc_error).

:- func parse_ipc(string) = ipc_result.

:- func ipc_error_message(ipc_error) = string.

% Lookup of a JSON object member; the last duplicate key wins.
:- func json_lookup(json, string) = maybe(json).

:- func obj_lookup(list(pair(string, json)), string) = maybe(json).

% Small JSON text parser and compact writer, used for tool arguments, tool
% output and event lines.  The parser returns no on malformed JSON.
:- func parse_json_text(string) = maybe(json).

:- func write_json(json) = string.

:- implementation.

:- import_module char.
:- import_module int.
:- import_module string.

:- func backslash_char = char.
backslash_char = char.det_from_int(92).

:- func slash_char = char.
slash_char = char.det_from_int(47).

% ---------------------------------------------------------------------------
% Value decoding

:- type value_error
    --->    ve_hex(string)
    ;       ve_number(string)
    ;       ve_length(string)
    ;       ve_syntax(string).

:- type vp(T)
    --->    vok(T, list(char))
    ;       verr(value_error).

:- type take_res
    --->    take_ok(list(char), list(char))
    ;       take_short
    ;       take_negative.

:- type hex_res
    --->    hex_ok(string)
    ;       hex_err(string).

% Returns -1 on failure.
:- func hex_digit(char) = int.
hex_digit(C) = V :-
    char.to_int(C, N),
    (if N >= 48, N =< 57 then V = N - 48
     else if N >= 97, N =< 102 then V = N - 87
     else V = -1).

:- func decode_hex(list(char)) = hex_res.
decode_hex(Chars) = decode_hex_acc(Chars, []).

:- func decode_hex_acc(list(char), list(int)) = hex_res.
decode_hex_acc([], RevBytes) = decode_utf8(list.reverse(RevBytes), []).
decode_hex_acc([A, B | Rest], RevBytes) = Res :-
    (if hex_digit(A) >= 0, hex_digit(B) >= 0 then
        Byte = hex_digit(A) * 16 + hex_digit(B),
        Res = decode_hex_acc(Rest, [Byte | RevBytes])
     else
        Res = hex_err("invalid hex digit")).
decode_hex_acc([_], _) = hex_err("odd hex length").

:- func decode_utf8(list(int), list(char)) = hex_res.
decode_utf8([], RevChars) = hex_ok(string.from_char_list(list.reverse(RevChars))).
decode_utf8([B | Rest], RevChars) = Res :-
    (if B =< 127 then
        Res = decode_utf8(Rest, [char.det_from_int(B) | RevChars])
     else if B >= 194, B =< 223, Rest = [B2 | R2], cont_byte(B2) = yes then
        CP = (B - 192) * 64 + (B2 - 128),
        Res = decode_utf8(R2, [char.det_from_int(CP) | RevChars])
     else if B >= 224, B =< 239, Rest = [B2, B3 | R3],
             cont_byte(B2) = yes, cont_byte(B3) = yes then
        CP = (B - 224) * 4096 + (B2 - 128) * 64 + (B3 - 128),
        (if CP < 2048 ; (CP >= 55296, CP =< 57343) then
            Res = hex_err("invalid UTF-8")
         else
            Res = decode_utf8(R3, [char.det_from_int(CP) | RevChars]))
     else if B >= 240, B =< 244, Rest = [B2, B3, B4 | R4],
             cont_byte(B2) = yes, cont_byte(B3) = yes, cont_byte(B4) = yes then
        CP = (B - 240) * 262144 + (B2 - 128) * 4096 + (B3 - 128) * 64 + (B4 - 128),
        (if CP < 65536 ; CP > 1114111 then
            Res = hex_err("invalid UTF-8")
         else
            Res = decode_utf8(R4, [char.det_from_int(CP) | RevChars]))
     else
        Res = hex_err("invalid UTF-8")).

:- func cont_byte(int) = bool.
cont_byte(B) = (if B >= 128, B =< 191 then yes else no).

:- func take_chars(int, list(char)) = take_res.
take_chars(N, Chars) = Res :-
    (if N < 0 then Res = take_negative
     else if N = 0 then Res = take_ok([], Chars)
     else if Chars = [C | Rest] then
        Sub = take_chars(N - 1, Rest),
        ( Sub = take_ok(Taken, Rest2) ->
            Res = take_ok([C | Taken], Rest2)
        ; Sub = take_short ->
            Res = take_short
        ; Res = take_short
        )
     else Res = take_short).

:- func parse_len_colon(list(char)) = vp(int).
parse_len_colon(Chars) = Res :-
    split_digits(Chars, RevDigits, Rest),
    (if Rest = [':' | After] then
        (if RevDigits = [] then
            Res = verr(ve_syntax("missing length"))
         else
            LenStr = string.from_char_list(RevDigits),
            (if valid_digits(LenStr) = yes, string.to_int(LenStr, N), N >= 0 then
                Res = vok(N, After)
             else
                Res = verr(ve_syntax("invalid length")))
        )
     else
        Res = verr(ve_syntax("missing ':' after length"))).

:- pred split_digits(list(char)::in, list(char)::out, list(char)::out) is det.
split_digits(Chars, RevDigits, Rest) :-
    (if Chars = [C | More], char.to_int(C) >= 48, char.to_int(C) =< 57 then
        split_digits(More, RevDigits0, Rest),
        RevDigits = [C | RevDigits0]
     else
        RevDigits = [],
        Rest = Chars
    ).

:- func valid_digits(string) = bool.
valid_digits(S) = valid_digits_list(string.to_char_list(S)).

:- func valid_digits_list(list(char)) = bool.
valid_digits_list([]) = yes.
valid_digits_list([C | Rest]) = B :-
    char.to_int(C, N),
    (if N >= 48, N =< 57 then B = valid_digits_list(Rest) else B = no).

:- func valid_json_number(string) = bool.
valid_json_number(S) = valid_number_state(string.to_char_list(S), 0, no).

:- func valid_number_state(list(char), int, bool) = bool.
% Start state is 0; the Bool argument is unused except to keep the helper total
% when a caller supplies an invalid state.
valid_number_state([], State, _) = (if (State = 1 ; State = 2 ; State = 4 ; State = 7) then yes else no).
valid_number_state([C | Rest], State, _) = valid_number_state(Rest, Next, no) :-
    N = char.to_int(C),
    Next = next_number_state(State, N).

:- func next_number_state(int, int) = int.
next_number_state(State, N) = Next :-
    (if State = 0 then
        (if N = 45 then Next = 8
         else if N = 48 then Next = 1
         else if N >= 49, N =< 57 then Next = 2
         else Next = -1)
     else if State = 8 then
        (if N = 48 then Next = 1
         else if N >= 49, N =< 57 then Next = 2
         else Next = -1)
     else if State = 1 then
        (if N = 46 then Next = 3
         else if N = 101 then Next = 5
         else if N = 69 then Next = 5
         else Next = -1)
     else if State = 2 then
        (if N >= 48, N =< 57 then Next = 2
         else if N = 46 then Next = 3
         else if N = 101 then Next = 5
         else if N = 69 then Next = 5
         else Next = -1)
     else if State = 3 then
        (if N >= 48, N =< 57 then Next = 4 else Next = -1)
     else if State = 4 then
        (if N >= 48, N =< 57 then Next = 4
         else if N = 101 then Next = 5
         else if N = 69 then Next = 5
         else Next = -1)
     else if State = 5 then
        (if N = 43 then Next = 6
         else if N = 45 then Next = 6
         else if N >= 48, N =< 57 then Next = 7
         else Next = -1)
     else if State = 6 then
        (if N >= 48, N =< 57 then Next = 7 else Next = -1)
     else if State = 7 then
        (if N >= 48, N =< 57 then Next = 7 else Next = -1)
     else Next = -1).

:- func parse_value(list(char)) = vp(json).
parse_value(Chars) = Res :-
    (if Chars = [C | Rest] then
        (if C = 'n' then Res = vok(jnull, Rest)
         else if C = 'f' then Res = vok(jbool(no), Rest)
         else if C = 't' then Res = vok(jbool(yes), Rest)
         else if C = 'd' then Res = parse_number_token(Rest)
         else if C = 's' then Res = parse_string_value(Rest)
         else if C = 'a' then Res = parse_array(Rest, [])
         else if C = 'o' then Res = parse_object(Rest, [])
         else Res = verr(ve_syntax("unexpected value tag")))
     else
        Res = verr(ve_syntax("empty value"))).

:- func parse_number_token(list(char)) = vp(json).
parse_number_token(Chars) = Res :-
    PR = parse_len_colon(Chars),
    ( PR = vok(Len, After) ->
        ( take_chars(Len, After) = take_ok(Taken, Rest) ->
            Text = string.from_char_list(Taken),
            (if valid_json_number(Text) = yes then
                Res = vok(jnum(Text), Rest)
             else
                Res = verr(ve_number(Text)))
        ; Res = verr(ve_length("number shorter than declared length"))
        )
    ; PR = verr(E) ->
        Res = verr(E)
    ; Res = verr(ve_syntax("malformed number"))
    ).

:- func parse_string_value(list(char)) = vp(json).
parse_string_value(Chars) = Res :-
    PR = parse_len_colon(Chars),
    ( PR = vok(Len, After) ->
        ( take_chars(Len * 2, After) = take_ok(HexChars, Rest) ->
            HR = decode_hex(HexChars),
            ( HR = hex_ok(Decoded) ->
                Res = vok(jstr(Decoded), Rest)
            ; HR = hex_err(Why) ->
                Res = verr(ve_hex(Why))
            ; Res = verr(ve_hex("bad hex"))
            )
        ; Res = verr(ve_length("string shorter than declared length"))
        )
    ; PR = verr(E) ->
        Res = verr(E)
    ; Res = verr(ve_syntax("malformed string"))
    ).

:- func parse_string_token(list(char)) = vp(string).
parse_string_token(Chars) = Res :-
    (if Chars = ['s' | Rest] then
        SV = parse_string_value(Rest),
        ( SV = vok(jstr(S), After) ->
            Res = vok(S, After)
        ; SV = vok(_, _) ->
            Res = verr(ve_syntax("object key is not a string"))
        ; SV = verr(E) ->
            Res = verr(E)
        ; Res = verr(ve_syntax("malformed string token"))
        )
     else
        Res = verr(ve_syntax("object key must be a string token"))).

:- func parse_array(list(char), list(json)) = vp(json).
parse_array(Chars, Acc) = Res :-
    (if Chars = ['e' | Rest] then
        Res = vok(jarr(list.reverse(Acc)), Rest)
     else
        VR = parse_value(Chars),
        ( VR = vok(V, Rest2) ->
            Res = parse_array(Rest2, [V | Acc])
        ; VR = verr(E) ->
            Res = verr(E)
        ; Res = verr(ve_syntax("malformed array"))
        )).

:- func parse_object(list(char), list(pair(string, json))) = vp(json).
parse_object(Chars, Acc) = Res :-
    (if Chars = ['e' | Rest] then
        Res = vok(jobj(list.reverse(Acc)), Rest)
     else
        KR = parse_string_token(Chars),
        ( KR = vok(Key, Rest1) ->
            VR = parse_value(Rest1),
            ( VR = vok(Val, Rest2) ->
                Res = parse_object(Rest2, [pair(Key, Val) | Acc])
            ; VR = verr(E) ->
                Res = verr(E)
            ; Res = verr(ve_syntax("malformed object value"))
            )
        ; KR = verr(E) ->
            Res = verr(E)
        ; Res = verr(ve_syntax("malformed object key"))
        )).

% ---------------------------------------------------------------------------
% Lines and stream messages

:- type lines_res
    --->    lines_ok(list(string))
    ;       lines_err(string).

:- func split_lines(string) = lines_res.
split_lines(Str) = split_lines_loop(string.to_char_list(Str), [], []).

:- func split_lines_loop(list(char), list(char), list(string)) = lines_res.
split_lines_loop(Chars, Cur, RevLines) = Res :-
    (if Chars = [] then
        (if Cur = [] then
            Res = lines_ok(list.reverse(RevLines))
         else
            Res = lines_err("line does not end with newline"))
     else if Chars = ['\n' | Rest] then
        Line = string.from_rev_char_list(Cur),
        Res = split_lines_loop(Rest, [], [Line | RevLines])
     else if Chars = [C | Rest] then
        Res = split_lines_loop(Rest, [C | Cur], RevLines)
     else
        Res = lines_err("bad line")).

:- type pstate
    --->    pstate(
                list(ipc_frame),        % reversed frames
                maybe(ipc_tail_info),
                maybe(string),          % X failure detail
                bool                    % Z seen
            ).

:- type step_res
    --->    step_ok(pstate)
    ;       step_err(ipc_error).

parse_ipc(Str) = Result :-
    ( split_lines(Str) = lines_ok(Lines) ->
        (if Lines = [] then
            Result = ipc_bad(ipc_missing_magic)
         else if Lines = [First | Rest] then
            (if First = "SKIPC1" then
                parse_loop(Rest, 2, pstate([], no, no, no), Result)
             else
                Result = ipc_bad(ipc_bad_magic(1, First)))
         else
            Result = ipc_bad(ipc_missing_magic))
     ; split_lines(Str) = lines_err(_) ->
        Result = ipc_bad(ipc_unterminated_line)
     ; Result = ipc_bad(ipc_unterminated_line)).

:- pred parse_loop(list(string)::in, int::in, pstate::in, ipc_result::out) is det.
parse_loop(Lines, LineNo, State, Result) :-
    State = pstate(FramesRev, Tail, Failure, Ended),
    (if Lines = [Line | Rest] then
        (if Ended = yes then
            Result = ipc_bad(ipc_message_after_end(LineNo))
         else if Failure = yes(_) then
            Result = ipc_bad(ipc_message_after_error(LineNo))
         else if Line = "" then
            Result = ipc_bad(ipc_empty_line(LineNo))
         else
            step_line(Line, LineNo, State, Step),
            ( Step = step_ok(Next) ->
                parse_loop(Rest, LineNo + 1, Next, Result)
            ; Step = step_err(E) ->
                Result = ipc_bad(E)
            ; Result = ipc_bad(ipc_missing_end)
            )
        )
     else
        (if Failure = yes(Detail) then
            Result = ipc_ok(ipc_stream(list.reverse(FramesRev), Tail, yes(Detail)))
         else if Ended = yes then
            (if Tail = no then
                Result = ipc_bad(ipc_missing_tail)
             else
                Result = ipc_ok(ipc_stream(list.reverse(FramesRev), Tail, no)))
         else
            Result = ipc_bad(ipc_missing_end)
        )).

:- pred step_line(string::in, int::in, pstate::in, step_res::out) is det.
step_line(Line, LineNo, State, Step) :-
    State = pstate(FramesRev, Tail, Failure, Ended),
    Words = string.words(Line),
    (if Words = [Kind | Args] then
        (if Kind = "F" then
            (if Tail = yes(_) then
                Step = step_err(ipc_bad_message(LineNo, "frame after tail"))
             else
                parse_frame_line(Args, LineNo, FrameRes),
                ( FrameRes = ok_frame(Frame) ->
                    Step = step_ok(pstate([Frame | FramesRev], Tail, Failure, Ended))
                ; FrameRes = err_frame(E) ->
                    Step = step_err(E)
                ; Step = step_err(ipc_bad_frame(LineNo, "bad frame"))
                )
            )
         else if Kind = "T" then
            (if Tail = yes(_) then
                Step = step_err(ipc_bad_message(LineNo, "second tail message"))
             else
                parse_tail_line(Args, LineNo, TailRes),
                ( TailRes = ok_tail(Info) ->
                    Step = step_ok(pstate(FramesRev, yes(Info), Failure, Ended))
                ; TailRes = err_tail(E) ->
                    Step = step_err(E)
                ; Step = step_err(ipc_bad_tail(LineNo, "bad tail"))
                )
            )
         else if Kind = "X" then
            (if Failure = yes(_) then
                Step = step_err(ipc_bad_message(LineNo, "second error message"))
             else
                parse_error_line(Args, LineNo, ErrorRes),
                ( ErrorRes = ok_error(Detail) ->
                    Step = step_ok(pstate(FramesRev, Tail, yes(Detail), Ended))
                ; ErrorRes = err_error(E) ->
                    Step = step_err(E)
                ; Step = step_err(ipc_bad_error(LineNo, "bad error"))
                )
            )
         else if Kind = "Z" then
            (if Args = [] then
                (if Tail = no then
                    Step = step_err(ipc_missing_tail)
                 else
                    Step = step_ok(pstate(FramesRev, Tail, Failure, yes)))
             else
                Step = step_err(ipc_bad_message(LineNo, "Z has arguments"))
            )
         else
            Step = step_err(ipc_bad_message(LineNo, Kind)))
     else
        Step = step_err(ipc_bad_message(LineNo, "empty message"))).

:- type frame_res
    --->    ok_frame(ipc_frame)
    ;       err_frame(ipc_error).

:- pred parse_frame_line(list(string)::in, int::in, frame_res::out) is det.
parse_frame_line(Args, LineNo, Res) :-
    (if Args = [SeqStr, AtStr, ShaStr, ValStr] then
        (if parse_uint(SeqStr, Seq) then
            At = parse_at(AtStr),
            (if valid_sha(ShaStr) = yes then
                VR = parse_value(string.to_char_list(ValStr)),
                ( VR = vok(Val, []) ->
                    Res = ok_frame(ipc_frame(Seq, At, ShaStr, Val))
                ; VR = vok(_, _) ->
                    Res = err_frame(ipc_bad_value(LineNo, "trailing bytes after value"))
                ; VR = verr(E) ->
                    Res = err_frame(value_error_to_ipc(LineNo, E))
                ; Res = err_frame(ipc_bad_value(LineNo, "malformed value"))
                )
             else
                Res = err_frame(ipc_bad_hex(LineNo, "frame hash is not 64 lowercase hex digits"))
            )
         else
            Res = err_frame(ipc_bad_decimal(LineNo, "invalid frame sequence"))
        )
     else
        Res = err_frame(ipc_bad_frame(LineNo, "F expects 4 arguments"))).

:- func value_error_to_ipc(int, value_error) = ipc_error.
value_error_to_ipc(LineNo, ve_hex(Why)) = ipc_bad_hex(LineNo, Why).
value_error_to_ipc(LineNo, ve_number(Why)) = ipc_bad_decimal(LineNo, Why).
value_error_to_ipc(LineNo, ve_length(Why)) = ipc_bad_value(LineNo, Why).
value_error_to_ipc(LineNo, ve_syntax(Why)) = ipc_bad_value(LineNo, Why).

:- type tail_res
    --->    ok_tail(ipc_tail_info)
    ;       err_tail(ipc_error).

:- pred parse_tail_line(list(string)::in, int::in, tail_res::out) is det.
parse_tail_line(Args, LineNo, Res) :-
    (if Args = [StateStr, OffsetStr, DetailHex] then
        parse_tail_fields(StateStr, OffsetStr, DetailHex, LineNo, Res)
     else if Args = [StateStr, OffsetStr] then
        parse_tail_fields(StateStr, OffsetStr, "", LineNo, Res)
     else
        Res = err_tail(ipc_bad_tail(LineNo, "T expects state, offset and detail"))).

:- pred parse_tail_fields(string::in, string::in, string::in, int::in, tail_res::out) is det.
parse_tail_fields(StateStr, OffsetStr, DetailHex, LineNo, Res) :-
    (if parse_tail_state(StateStr) = yes(TailState) then
        (if parse_uint(OffsetStr, Offset) then
            ( decode_hex(string.to_char_list(DetailHex)) = hex_ok(Detail) ->
                Res = ok_tail(ipc_tail_info(TailState, Offset, Detail))
            ; decode_hex(string.to_char_list(DetailHex)) = hex_err(Why) ->
                Res = err_tail(ipc_bad_hex(LineNo, Why))
            ; Res = err_tail(ipc_bad_hex(LineNo, "bad detail hex"))
            )
         else
            Res = err_tail(ipc_bad_decimal(LineNo, "invalid tail offset"))
        )
     else
        Res = err_tail(ipc_bad_tail(LineNo, "unknown tail state"))).

:- func parse_tail_state(string) = maybe(ipc_tail).
parse_tail_state(Str) = Res :-
    (if Str = "clean" then Res = yes(tail_clean)
     else if Str = "torn" then Res = yes(tail_torn)
     else if Str = "corrupt" then Res = yes(tail_corrupt)
     else Res = no).

:- type error_res
    --->    ok_error(string)
    ;       err_error(ipc_error).

:- pred parse_error_line(list(string)::in, int::in, error_res::out) is det.
parse_error_line(Args, LineNo, Res) :-
    (if Args = [DetailHex] then
        parse_error_detail(DetailHex, LineNo, Res)
     else if Args = [] then
        parse_error_detail("", LineNo, Res)
     else
        Res = err_error(ipc_bad_error(LineNo, "X expects one detail argument"))).

:- pred parse_error_detail(string::in, int::in, error_res::out) is det.
parse_error_detail(DetailHex, LineNo, Res) :-
    ( decode_hex(string.to_char_list(DetailHex)) = hex_ok(Detail) ->
        Res = ok_error(Detail)
    ; decode_hex(string.to_char_list(DetailHex)) = hex_err(Why) ->
        Res = err_error(ipc_bad_hex(LineNo, Why))
    ; Res = err_error(ipc_bad_hex(LineNo, "bad detail hex"))
    ).

:- pred parse_uint(string::in, int::out) is semidet.
parse_uint(Str, N) :-
    Str \= "",
    valid_digits(Str) = yes,
    string.to_int(Str, N),
    N >= 0.

:- func parse_at(string) = maybe(int).
parse_at(Str) = Res :-
    (if Str = "-" then Res = no
     else if parse_uint(Str, N) then Res = yes(N)
     else Res = no).

:- func valid_sha(string) = bool.
valid_sha(Str) = B :-
    (if string.length(Str) = 64 then
        valid_sha_chars(string.to_char_list(Str)) = B
     else
        B = no).

:- func valid_sha_chars(list(char)) = bool.
valid_sha_chars([]) = yes.
valid_sha_chars([C | Rest]) = B :-
    (if hex_digit(C) >= 0 then B = valid_sha_chars(Rest) else B = no).

ipc_error_message(ipc_missing_magic) = "missing SKIPC1 magic line".
ipc_error_message(ipc_bad_magic(N, Text)) =
    "line " ++ int_to_string(N) ++ ": bad magic: " ++ Text.
ipc_error_message(ipc_unterminated_line) = "stream ends without a newline".
ipc_error_message(ipc_empty_line(N)) =
    "line " ++ int_to_string(N) ++ ": empty line".
ipc_error_message(ipc_bad_message(N, Why)) =
    "line " ++ int_to_string(N) ++ ": bad message: " ++ Why.
ipc_error_message(ipc_bad_frame(N, Why)) =
    "line " ++ int_to_string(N) ++ ": bad frame: " ++ Why.
ipc_error_message(ipc_bad_tail(N, Why)) =
    "line " ++ int_to_string(N) ++ ": bad tail: " ++ Why.
ipc_error_message(ipc_bad_error(N, Why)) =
    "line " ++ int_to_string(N) ++ ": bad error message: " ++ Why.
ipc_error_message(ipc_bad_hex(N, Why)) =
    "line " ++ int_to_string(N) ++ ": bad hex: " ++ Why.
ipc_error_message(ipc_bad_value(N, Why)) =
    "line " ++ int_to_string(N) ++ ": bad value: " ++ Why.
ipc_error_message(ipc_bad_decimal(N, Why)) =
    "line " ++ int_to_string(N) ++ ": bad decimal field: " ++ Why.
ipc_error_message(ipc_missing_tail) = "stream has Z without a tail message".
ipc_error_message(ipc_missing_end) = "stream ends without Z or X".
ipc_error_message(ipc_message_after_end(N)) =
    "line " ++ int_to_string(N) ++ ": message after Z".
ipc_error_message(ipc_message_after_error(N)) =
    "line " ++ int_to_string(N) ++ ": message after X".

% ---------------------------------------------------------------------------
% Object lookup

:- func obj_lookup_acc(list(pair(string, json)), string, maybe(json)) = maybe(json).
obj_lookup(Fields, Key) = obj_lookup_acc(Fields, Key, no).
obj_lookup_acc([], _, Found) = Found.
obj_lookup_acc([K - V | Rest], Key, Found) = Res :-
    (if K = Key then
        Res = obj_lookup_acc(Rest, Key, yes(V))
     else
        Res = obj_lookup_acc(Rest, Key, Found)).


json_lookup(Value, Key) = Res :-
    (if Value = jobj(Fields) then Res = obj_lookup(Fields, Key) else Res = no).

% ---------------------------------------------------------------------------
% Small JSON text parser

:- type jp(T)
    --->    jok(T, list(char))
    ;       jerr(string).

parse_json_text(Str) = Res :-
    (if (parse_json_value(skip_ws(string.to_char_list(Str))) = jok(V, Rest),
         skip_ws(Rest) = []) then
        Res = yes(V)
     else
        Res = no).

:- func skip_ws(list(char)) = list(char).
skip_ws(Chars) = Res :-
    (if Chars = [C | Rest], (C = ' ' ; C = '\t' ; C = '\n' ; C = '\r') then
        Res = skip_ws(Rest)
     else
        Res = Chars).

:- func parse_json_value(list(char)) = jp(json).
parse_json_value(Chars) = Res :-
    (if Chars = ['n', 'u', 'l', 'l' | Rest] then Res = jok(jnull, Rest)
     else if Chars = ['t', 'r', 'u', 'e' | Rest] then Res = jok(jbool(yes), Rest)
     else if Chars = ['f', 'a', 'l', 's', 'e' | Rest] then Res = jok(jbool(no), Rest)
     else if Chars = ['"' | Rest] then
        SR = parse_json_string(Rest, []),
        ( SR = jok(S, After) ->
            Res = jok(jstr(S), After)
        ; SR = jerr(E) ->
            Res = jerr(E)
        ; Res = jerr("bad string")
        )
     else if Chars = ['[' | Rest] then
        parse_json_array(skip_ws(Rest), []) = Res
     else if Chars = ['{' | Rest] then
        parse_json_object(skip_ws(Rest), []) = Res
     else
        parse_json_number(Chars) = Res).

:- func parse_json_array(list(char), list(json)) = jp(json).
parse_json_array(Chars, Acc) = Res :-
    (if Chars = [']' | Rest] then
        Res = jok(jarr(list.reverse(Acc)), Rest)
     else
        parse_json_array_elem(Chars, Acc) = Res).

:- func parse_json_array_elem(list(char), list(json)) = jp(json).
parse_json_array_elem(Chars, Acc) = Res :-
    VR = parse_json_value(Chars),
    ( VR = jok(V, Rest1) ->
        parse_json_after_elem(skip_ws(Rest1), [V | Acc]) = Res
    ; VR = jerr(E) ->
        Res = jerr(E)
    ; Res = jerr("bad array element")).

:- func parse_json_after_elem(list(char), list(json)) = jp(json).
parse_json_after_elem(Chars, Acc) = Res :-
    (if Chars = [']' | Rest] then
        Res = jok(jarr(list.reverse(Acc)), Rest)
     else if Chars = [',' | Rest] then
        parse_json_array_elem(skip_ws(Rest), Acc) = Res
     else
        Res = jerr("expected ',' or ']'")).

:- func parse_json_object(list(char), list(pair(string, json))) = jp(json).
parse_json_object(Chars, Acc) = Res :-
    (if Chars = ['}' | Rest] then
        Res = jok(jobj(list.reverse(Acc)), Rest)
     else if Chars = ['"' | Rest] then
        KR = parse_json_string(Rest, []),
        ( KR = jok(Key, AfterKey) ->
            (if skip_ws(AfterKey) = [':' | AfterColon] then
                VR = parse_json_value(skip_ws(AfterColon)),
                ( VR = jok(Val, AfterVal) ->
                    parse_json_object_after(skip_ws(AfterVal), [pair(Key, Val) | Acc]) = Res
                ; VR = jerr(E) ->
                    Res = jerr(E)
                ; Res = jerr("bad object value"))
             else
                Res = jerr("expected ':' after object key"))
        ; KR = jerr(E) ->
            Res = jerr(E)
        ; Res = jerr("bad object key"))
     else
        Res = jerr("expected object key or '}'")).

:- func parse_json_object_after(list(char), list(pair(string, json))) = jp(json).
parse_json_object_after(Chars, Acc) = Res :-
    (if Chars = ['}' | Rest] then
        Res = jok(jobj(list.reverse(Acc)), Rest)
     else if Chars = [',' | Rest] then
        parse_json_object(skip_ws(Rest), Acc) = Res
     else
        Res = jerr("expected ',' or '}'")).

:- func parse_json_string(list(char), list(char)) = jp(string).
parse_json_string(Chars, AccRev) = Res :-
    (if Chars = ['"' | Rest] then
        Res = jok(string.from_rev_char_list(AccRev), Rest)
     else if Chars = ['\\' | Rest] then
        parse_json_escape(Rest, AccRev) = Res
     else if Chars = [C | Rest] then
        (if char.to_int(C) < 32 then
            Res = jerr("control character in string")
         else
            parse_json_string(Rest, [C | AccRev]) = Res)
     else
        Res = jerr("unterminated string")).

:- func parse_json_escape(list(char), list(char)) = jp(string).
parse_json_escape(Chars, AccRev) = Res :-
    (if Chars = [C | Rest] then
        (if C = '"' then parse_json_string(Rest, ['"' | AccRev]) = Res
         else if C = backslash_char then parse_json_string(Rest, [backslash_char | AccRev]) = Res
         else if C = slash_char then parse_json_string(Rest, [slash_char | AccRev]) = Res
         else if C = 'b' then parse_json_string(Rest, ['\b' | AccRev]) = Res
         else if C = 'f' then parse_json_string(Rest, ['\f' | AccRev]) = Res
         else if C = 'n' then parse_json_string(Rest, ['\n' | AccRev]) = Res
         else if C = 'r' then parse_json_string(Rest, ['\r' | AccRev]) = Res
         else if C = 't' then parse_json_string(Rest, ['\t' | AccRev]) = Res
         else if C = 'u' then
            (if (take_chars(4, Rest) = take_ok(Hex, After), valid_hex4(Hex) = yes) then
                Code = parse_u4(Hex),
                (if Code >= 55296, Code =< 56319 then
                    (if (After = [backslash_char, 'u' | LowRest],
                        take_chars(4, LowRest) = take_ok(LowHex, AfterLow),
                        valid_hex4(LowHex) = yes) then
                        Low = parse_u4(LowHex),
                        (if Low >= 56320, Low =< 57343 then
                            CP = 65536 + (Code - 55296) * 1024 + (Low - 56320),
                            add_utf8(CP, AccRev, Acc2),
                            parse_json_string(AfterLow, Acc2) = Res
                         else
                            Res = jerr("invalid low surrogate"))
                     else
                        Res = jerr("missing low surrogate"))
                 else if Code >= 56320, Code =< 57343 then
                    Res = jerr("unpaired low surrogate")
                 else
                    add_utf8(Code, AccRev, Acc2),
                    parse_json_string(After, Acc2) = Res)
             else
                Res = jerr("invalid unicode escape"))
         else
            Res = jerr("unknown string escape"))
     else
        Res = jerr("truncated escape")).

:- func valid_hex4(list(char)) = bool.
valid_hex4(Hex) = B :-
    (if string.length(string.from_char_list(Hex)) = 4 then
        valid_hex4_chars(Hex) = B
     else
        B = no).

:- func valid_hex4_chars(list(char)) = bool.
valid_hex4_chars([]) = yes.
valid_hex4_chars([C | Rest]) = B :-
    (if hex_digit(C) >= 0 then B = valid_hex4_chars(Rest) else B = no).

:- func parse_u4(list(char)) = int.
parse_u4(Hex) = parse_u4_acc(Hex, 0).

:- func parse_u4_acc(list(char), int) = int.
parse_u4_acc([], N) = N.
parse_u4_acc([C | Rest], N) = parse_u4_acc(Rest, N * 16 + hex_digit(C)).

:- pred add_utf8(int::in, list(char)::in, list(char)::out) is det.
add_utf8(CP, Acc, Out) :-
    Out = [char.det_from_int(CP) | Acc].

:- func parse_json_number(list(char)) = jp(json).
parse_json_number(Chars) = Res :-
    take_number_chars(Chars, RevToken, Rest),
    (if RevToken = [] then
        Res = jerr("expected value")
     else
        Token = string.from_char_list(RevToken),
        (if valid_json_number(Token) = yes then
            Res = jok(jnum(Token), Rest)
         else
            Res = jerr("invalid number"))).

:- pred take_number_chars(list(char)::in, list(char)::out, list(char)::out) is det.
take_number_chars(Chars, RevToken, Rest) :-
    (if Chars = [C | More], is_number_char(C) = yes then
        take_number_chars(More, Rev0, Rest),
        RevToken = [C | Rev0]
     else
        RevToken = [],
        Rest = Chars
    ).

:- func is_number_char(char) = bool.
is_number_char(C) = B :-
    N = char.to_int(C),
    (if (N >= 48, N =< 57) ; N = 45 ; N = 43 ; N = 46 ; N = 101 ; N = 69 then
        B = yes
     else
        B = no).

% ---------------------------------------------------------------------------
% JSON writer

write_json(jnull) = "null".
write_json(jbool(yes)) = "true".
write_json(jbool(no)) = "false".
write_json(jnum(N)) = N.
write_json(jstr(S)) = "\"" ++ escape_json_chars(string.to_char_list(S), []) ++ "\"".
write_json(jarr(Items)) = "[" ++ join_strings(map(write_json, Items), ",") ++ "]".
write_json(jobj(Fields)) = "{" ++ join_strings(map(write_field, Fields), ",") ++ "}".

:- func write_field(pair(string, json)) = string.
write_field(K - V) = write_json(jstr(K)) ++ ":" ++ write_json(V).

:- func join_strings(list(string), string) = string.
join_strings(Items, Sep) = Res :-
    (if Items = [] then Res = ""
     else if Items = [S] then Res = S
     else if Items = [S | Rest] then Res = S ++ Sep ++ join_strings(Rest, Sep)
     else Res = "").

:- func escape_json_chars(list(char), list(string)) = string.
escape_json_chars([], Acc) = string.append_list(list.reverse(Acc)).
escape_json_chars([C | Rest], Acc) = escape_json_chars(Rest, [Piece | Acc]) :-
    Piece = escape_json_char(C).

:- func escape_json_char(char) = string.
escape_json_char(C) = Piece :-
    N = char.to_int(C),
    (if C = '"' then Piece = "\\\""
     else if C = backslash_char then Piece = "\\\\"
     else if C = '\b' then Piece = "\\b"
     else if C = '\f' then Piece = "\\f"
     else if C = '\n' then Piece = "\\n"
     else if C = '\r' then Piece = "\\r"
     else if C = '\t' then Piece = "\\t"
     else if N < 32 then
        Piece = "\\u00" ++ hex_digit_char(N / 16) ++ hex_digit_char(N mod 16)
     else
        Piece = string.from_char_list([C])).

:- func hex_digit_char(int) = string.
hex_digit_char(N) = Res :-
    (if N >= 0, N =< 9 then Res = string.from_char_list([char.det_from_int(48 + N)])
     else if N >= 10, N =< 15 then Res = string.from_char_list([char.det_from_int(87 + N)])
     else Res = "?").

