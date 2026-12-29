% Historical chat request reconstruction from journal records.
%
% Implements the Chat Completions path of src/journal.rs::turns_for and
% src/provider/chat.rs::render_checked for PromptVersion V1/V2. Object keys
% are sorted recursively when serialized, matching serde_json::Value's BTreeMap
% representation used by json! and serde_json::to_value.
%
% Cases that cannot be represented faithfully (user-requested subagent results
% embedded in a Say turn, or malformed recorded params) return an explicit
% error instead of omitting content.

:- module request.

:- interface.

:- import_module ipc.
:- import_module list.
:- import_module maybe.
:- import_module records.
:- import_module replay.

% Rebuild the exact Chat Completions request body for the model intent at
% 0-based record index Index in the replay state. The result is UTF-8 text
% without a trailing newline.
:- func reconstruct_chat_request(replay_state, int) = maybe_error(string).

% The same operation over the record list, matching journal::rebuild_request.
:- func reconstruct_chat_request_records(list(record), int) = maybe_error(string).

% Serialize a JSON value with recursively sorted object keys, matching
% serde_json::Value's BTreeMap representation.
:- func write_json_sorted(json) = string.

:- implementation.

:- import_module bool.
:- import_module char.
:- import_module int.
:- import_module ipc.
:- import_module list.
:- import_module pair.
:- import_module records.
:- import_module string.

:- type prompt_version
    --->    pv_v1
    ;       pv_v2.

:- type turn
    --->    turn_user(string, list(picture))
    ;       turn_reply(model_reply, maybe(model_request))
    ;       turn_answer(tool_call, string).

% ---------------------------------------------------------------------------
% Entry points

reconstruct_chat_request(State, Index) =
    reconstruct_chat_request_records(state_records(State), Index).

reconstruct_chat_request_records(Records, Index) = Res :-
    (if list_index(Records, Index) = yes(Record) then
        (if Record = rec_intent(intent_rec(_, eff_model(MReq))) then
            (if MReq = model_request(Api, BaseUrl, _Billing, System, Params, _Sha, _Price, _Reserved) then
                (if Api = api_chat then
                    rebuild_chat(Records, Index, BaseUrl, System, Params) = Res
                 else
                    Res = error("request reconstruction supports only the chat API")
                )
             else
                Res = error("bad model request")
            )
         else
            Res = error("record " ++ int_to_string(Index) ++ " is not a model intent")
        )
     else
        Res = error("record index out of range")
    ).

% ---------------------------------------------------------------------------
% Chat request body

:- func rebuild_chat(list(record), int, string, maybe(string), json) = maybe_error(string).
rebuild_chat(Records, Index, BaseUrl, System, Params) = Res :-
    (if prompt_version_of(Params) = ok(Version) then
        Prefix = take_records(Records, Index),
        (if sent_turns(Prefix, Params, Version) = ok(Turns) then
            (if render_messages(BaseUrl, System, Params, Prefix, Turns, Version) = ok(Messages) then
                (if remove_param(Params, "last") = ok(Wire1),
                     remove_param(Wire1, "prompt_version") = ok(WireFinal) then
                    Body = insert_messages(WireFinal, jarr(Messages)),
                    Res = ok(write_json_sorted(Body))
                 else
                    Res = error("request params are not an object")
                )
             else
                Res = error("message rendering failed")
            )
        else
            Res = error("turn reconstruction failed")
        )
     else if prompt_version_of(Params) = error(E) then
        Res = error(E)
     else
        Res = error("unsupported prompt_version")
    ).

:- func prompt_version_of(json) = maybe_error(prompt_version).
prompt_version_of(Params) = Res :-
    (if Params = jobj(Fields) then
        (if obj_lookup(Fields, "prompt_version") = no then
            Res = ok(pv_v1)
         else if obj_lookup(Fields, "prompt_version") = yes(jnull) then
            Res = ok(pv_v1)
         else if obj_lookup(Fields, "prompt_version") = yes(jnum("1")) then
            Res = ok(pv_v1)
         else if obj_lookup(Fields, "prompt_version") = yes(jnum("2")) then
            Res = ok(pv_v2)
         else if obj_lookup(Fields, "prompt_version") = yes(Raw) then
            Res = error("unsupported prompt_version: " ++ write_json(Raw))
         else
            Res = ok(pv_v1))
     else
        Res = error("request params are not an object")).

:- func remove_param(json, string) = maybe_error(json).
remove_param(Params, Key) = Res :-
    (if Params = jobj(Fields) then
        Res = ok(jobj(remove_field(Fields, Key)))
     else
        Res = error("request params are not an object")).

:- func insert_messages(json, json) = json.
insert_messages(Params, Messages) = Res :-
    (if Params = jobj(Fields) then
        Res = jobj(insert_field(Fields, "messages", Messages))
     else
        Res = Params
    ).

:- func remove_field(list(pair(string, json)), string) = list(pair(string, json)).
remove_field([], _) = [].
remove_field([K - V | Rest], Key) = Res :-
    (if K = Key then Res = remove_field(Rest, Key)
     else Res = [K - V | remove_field(Rest, Key)]).

:- func insert_field(list(pair(string, json)), string, json) = list(pair(string, json)).
insert_field(Fields, Key, Value) = [Key - Value | remove_field(Fields, Key)].

% ---------------------------------------------------------------------------
% Turn reconstruction (journal::turns_for and journal::sent)

:- func sent_turns(list(record), json, prompt_version) = maybe_error(list(turn)).
sent_turns(Records, Params, Version) = Res :-
    (if turns_for(Records, Version) = ok(Turns0) then
        (if param_last(Params) = Last then
            Res = ok(tell_last(Turns0, Last))
         else
            Res = error("request params are not an object")
        )
     else
        Res = turns_for(Records, Version)
    ).

:- func param_last(json) = maybe(string).
param_last(Params) = Res :-
    (if Params = jobj(Fields), obj_lookup(Fields, "last") = yes(jstr(S)) then
        Res = yes(S)
     else
        Res = no
    ).

:- func turns_for(list(record), prompt_version) = maybe_error(list(turn)).
turns_for(Records, Version) = Res :-
    ShortInfo = last_shortened(Records),
    BuildResult = build_turns(Records, 0, ShortInfo, Version, 0, [], no),
    (if BuildResult = ok(RevOut) then
        Res = ok(list.reverse(RevOut))
     else if BuildResult = error(E) then
        Res = error(E)
     else
        Res = error("turn reconstruction failed")
    ).

% (record_index, omit_before, by_user).
:- func last_shortened(list(record)) = pair(int, pair(int, bool)).
last_shortened(Records) = last_shortened_acc(zip_index(Records, 0), pair(0, pair(0, yes))).

:- func last_shortened_acc(list(pair(int, record)), pair(int, pair(int, bool)))
    = pair(int, pair(int, bool)).
last_shortened_acc([], Acc) = Acc.
last_shortened_acc([I - R | Rest], Acc0) = Acc :-
    (if R = rec_shortened(shortened_rec(Kept)) then
        (if Kept = no then
            Acc1 = pair(I, pair(I, yes))
         else if Kept = yes(newest(After, _Tokens)) then
            Before = min_int(After, I),
            Acc1 = pair(I, pair(Before, no))
         else
            Acc1 = Acc0
        )
     else
        Acc1 = Acc0
    ),
    Acc = last_shortened_acc(Rest, Acc1).

:- func min_int(int, int) = int.
min_int(A, B) = Res :-
    (if A < B then Res = A else Res = B).

:- func zip_index(list(T), int) = list(pair(int, T)).
zip_index([], _) = [].
zip_index([X | Rest], I) = [I - X | zip_index(Rest, I + 1)].

:- func build_turns(list(record), int, pair(int, pair(int, bool)), prompt_version,
    int, list(turn), maybe(model_request)) = maybe_error(list(turn)).
build_turns([], _, _, _, _, RevTurns, _) = ok(RevTurns).
build_turns([R | Rest], Index, ShortInfo, Version, Numbers, RevTurns, LastReq) = Res :-
    ShortInfo = _ShortIndex - (ShortBefore - ByUser),
    (if R = rec_say(say_rec(Text, By, Piped, Pictures, _Note, _With, Offers, _After)) then
        SayResult = build_say_text(Text, By, Piped, Offers, Numbers, Version),
        (if SayResult = ok(NumbersOut - Words0) then
            (if say_subagent_unsupported(Rest) = no then
                (if Index < ShortBefore, Pictures \= [] then
                    Names = map_picture_names(Pictures),
                    Notice = omitted_images(Names, ByUser, Version),
                    Words = Words0 ++ "\n\n" ++ Notice,
                    KeptPictures = []
                 else
                    Words = Words0,
                    KeptPictures = kept_pictures(Index, ShortBefore, Pictures)
                ),
                Res = build_turns(Rest, Index + 1, ShortInfo, Version, NumbersOut,
                    [turn_user(Words, KeptPictures) | RevTurns], LastReq)
             else
                Res = error("request reconstruction does not support subagent results embedded in a user turn")
            )
         else if SayResult = error(E) then
            Res = error(E)
         else
            Res = error("say reconstruction failed")
        )
     else if R = rec_page(page_rec(_, _, _, _, _, _, _, _, _, _, _, Links)) then
        Res = build_turns(Rest, Index + 1, ShortInfo, Version, Numbers + list.length(Links),
            RevTurns, LastReq)
     else if R = rec_search(search_rec(_, _, _, _, _, _, _, _, _, Links)) then
        Res = build_turns(Rest, Index + 1, ShortInfo, Version, Numbers + list.length(Links),
            RevTurns, LastReq)
     else if R = rec_undone(undone_rec(Files, Asked, _Commands)) then
        Notice = undone_changes(Asked, Files, Version),
        Res = build_turns(Rest, Index + 1, ShortInfo, Version, Numbers,
            [turn_user(Notice, []) | RevTurns], LastReq)
     else if R = rec_intent(intent_rec(_, eff_model(MReq))) then
        Res = build_turns(Rest, Index + 1, ShortInfo, Version, Numbers,
            RevTurns, yes(MReq))
     else if R = rec_receipt(receipt_rec(_Id, _Ms, out_model(M))) then
        (if M = model_reply(reply_completed, _, _, _, _, _, _, _, _, _, _, _, _, _Text, Calls, _Items, _, _, _, _) then
            RevTurns1 = tell_last_rev(RevTurns, asked_last(LastReq)),
            Answers = map_tool_answers(Calls, Rest, Index + 1, ShortBefore, ByUser, Version),
            NewTurns = [turn_reply(M, LastReq) | Answers],
            RevTurns2 = append_rev(NewTurns, RevTurns1),
            Res = build_turns(Rest, Index + 1, ShortInfo, Version, Numbers, RevTurns2, LastReq)
         else
            Res = build_turns(Rest, Index + 1, ShortInfo, Version, Numbers, RevTurns, LastReq)
        )
     else
        Res = build_turns(Rest, Index + 1, ShortInfo, Version, Numbers, RevTurns, LastReq)
    ).

:- func build_say_text(string, maybe(speaker), maybe(string), list(string), int,
    prompt_version) = maybe_error(pair(int, string)).
build_say_text(Text, By, Piped, Offers, Numbers, Version) = Res :-
    Words1 = append_piped(Text, By, Piped),
    (if Offers = [] then
        Words2 = Words1,
        Numbers1 = Numbers
     else
        Prefix = user_urls_prefix(Version),
        Marks = string.from_char_list([char.det_from_int(10214), char.det_from_int(10215)]),
        All = describe_addresses(Offers, Numbers, Prefix, Marks),
        Words2 = Words1 ++ "\n\n" ++ All,
        Numbers1 = Numbers + list.length(Offers)
    ),
    Res = ok(Numbers1 - Words2).

:- func append_piped(string, maybe(speaker), maybe(string)) = string.
append_piped(Text, _, no) = Text.
append_piped(Text, By, yes(P)) = Res :-
    (if By = yes(speaker_lead) then
        Res = Text ++ "\n\n" ++ P
     else
        Escaped = string.replace_all(P, "</", "<\\/"),
        Res = Text ++ "\n\n<stdin>\n" ++ Escaped ++ "\n</stdin>"
    ).

:- func user_urls_prefix(prompt_version) = string.
user_urls_prefix(pv_v1) = "[from Skein: the user wrote these addresses, and you can open them]".
user_urls_prefix(pv_v2) = "[from Skein: URLs provided by the user that you can open by number]".

:- func describe_addresses(list(string), int, string, string) = string.
describe_addresses(Offers, Before, Prefix, Marks) = Res :-
    Res = Prefix ++ describe_addresses_loop(Offers, Before, Marks, "").

:- func describe_addresses_loop(list(string), int, string, string) = string.
describe_addresses_loop([], _, _, Acc) = Acc.
describe_addresses_loop([O | Rest], Before, Marks, Acc) = Res :-
    N = Before + 1,
    Line = "\n" ++ Marks ++ int_to_string(N) ++ Marks ++ " " ++ O,
    Res = describe_addresses_loop(Rest, N, Marks, Acc ++ Line).

:- func map_picture_names(list(picture)) = list(string).
map_picture_names([]) = [].
map_picture_names([picture(Name, _, _) | Rest]) = [Name | map_picture_names(Rest)].

:- func kept_pictures(int, int, list(picture)) = list(picture).
kept_pictures(Index, ShortBefore, Pictures) = Res :-
    (if Index < ShortBefore then Res = [] else Res = Pictures).

:- func say_subagent_unsupported(list(record)) = bool.
say_subagent_unsupported([]) = no.
say_subagent_unsupported([R | Rest]) = Res :-
    (if R = rec_say(_) then Res = no
     else if R = rec_receipt(receipt_rec(_, _, out_model(M))) then
        (if model_reply_status(M) = reply_completed then Res = no
         else Res = say_subagent_unsupported(Rest))
     else if R = rec_intent(intent_rec(_, eff_tool(_))) then
        Res = yes
     else
        Res = say_subagent_unsupported(Rest)).

:- func model_reply_status(model_reply) = reply_status.
model_reply_status(model_reply(Status, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _)) = Status.

:- func previous_model_request(list(turn)) = maybe(model_request).
previous_model_request(Turns) = Res :-
    (if Turns = [turn_reply(_, Asked) | _] then
        Res = Asked
     else if Turns = [_ | Rest] then
        Res = previous_model_request(Rest)
     else
        Res = no
    ).

:- func asked_last(maybe(model_request)) = maybe(string).
asked_last(no) = no.
asked_last(yes(model_request(_, _, _, _, Params, _, _, _))) = param_last(Params).

:- func tell_last_rev(list(turn), maybe(string)) = list(turn).
tell_last_rev(RevTurns, Last) = list.reverse(tell_last(list.reverse(RevTurns), Last)).

:- func tell_last(list(turn), maybe(string)) = list(turn).
tell_last(Turns, Last) = Res :-
    (if Last = no then
        Res = Turns
     else if Last = yes(Told) then
        (if list.reverse(Turns) = [RevLast | RevRest] then
            (if RevLast = turn_user(Text, Pictures) then
                Updated = turn_user(Text ++ "\n\n" ++ Told, Pictures),
                Res = list.reverse([Updated | RevRest])
             else
                Res = Turns ++ [turn_user(Told, [])]
            )
         else
            Res = [turn_user(Told, [])]
        )
     else
        Res = Turns
    ).

:- func append_rev(list(turn), list(turn)) = list(turn).
append_rev(NewTurns, RevTurns) = list.reverse(NewTurns) ++ RevTurns.

:- func map_tool_answers(list(tool_call), list(record), int, int, bool, prompt_version)
    = list(turn).
map_tool_answers([], _, _, _, _, _) = [].
map_tool_answers([C | Rest], After, BaseIndex, ShortBefore, ByUser, Version) =
    [turn_answer(C, Content) | map_tool_answers(Rest, After, BaseIndex, ShortBefore, ByUser, Version)] :-
    tool_answer(After, C) = AtOpt - Whole,
    IsOut = is_out_answer(AtOpt, BaseIndex, ShortBefore),
    (if IsOut = yes then
        (if shortened_for(Whole, ByUser, Version) = yes(Shortened) then
            Content = Shortened
         else
            Content = Whole
        )
     else
        Content = Whole
    ).

:- func is_out_answer(maybe(int), int, int) = bool.
is_out_answer(no, _, _) = no.
is_out_answer(yes(At), BaseIndex, ShortBefore) =
    (if BaseIndex + At < ShortBefore then yes else no).

% ---------------------------------------------------------------------------
% tool_answer and shortened content

:- func tool_answer(list(record), tool_call) = pair(maybe(int), string).
tool_answer(After, tool_call(CallId, _, _)) = Res :-
    Answers = answers_prefix(After),
    Intent = find_tool_intent(Answers, CallId),
    (if Intent = no then
        Res = no - not_run_error
     else if Intent = yes(IntentId) then
        Found = find_tool_receipt(Answers, IntentId, 0),
        (if Found = yes(At - Content) then
            Res = yes(At) - Content
         else if find_tool_ask_answer(Answers, IntentId) = yes(At - Content) then
            Res = yes(At) - Content
         else
            Res = no - unknown_tool_error
        )
     else
        Res = no - unknown_tool_error
    ).

:- func unknown_tool_error = string.
unknown_tool_error = "{\"error\":\"outcome_unknown: the run stopped during this call; it was not repeated\"}".

:- func not_run_error = string.
not_run_error = "{\"error\":\"not_run: the run stopped before this call\"}".

:- func answers_prefix(list(record)) = list(record).
answers_prefix([]) = [].
answers_prefix([R | Rest]) = Res :-
    (if R = rec_say(_) then
        Res = []
     else if R = rec_receipt(receipt_rec(_, _, out_model(M))) then
        (if model_reply_status(M) = reply_completed then Res = []
         else Res = [R | answers_prefix(Rest)])
     else
        Res = [R | answers_prefix(Rest)]
    ).

:- func find_tool_intent(list(record), string) = maybe(string).
find_tool_intent([], _) = no.
find_tool_intent([R | Rest], CallId) = Res :-
    (if R = rec_intent(intent_rec(IntentId, eff_tool(tool_call(Cid, _, _)))) then
        (if Cid = CallId then Res = yes(IntentId)
         else Res = find_tool_intent(Rest, CallId))
     else
        Res = find_tool_intent(Rest, CallId)
    ).

:- func find_tool_receipt(list(record), string, int) = maybe(pair(int, string)).
find_tool_receipt([], _, _) = no.
find_tool_receipt([R | Rest], IntentId, At) = Res :-
    (if R = rec_receipt(receipt_rec(Id, _, out_tool(tool_result(_, _, Content, _)))) then
        (if Id = IntentId then Res = yes(At - Content)
         else Res = find_tool_receipt(Rest, IntentId, At + 1))
     else
        Res = find_tool_receipt(Rest, IntentId, At + 1)
    ).

:- func find_tool_ask_answer(list(record), string) = maybe(pair(int, string)).
find_tool_ask_answer(Answers, IntentId) = find_ask_acc(Answers, IntentId, no, 0).

:- func find_ask_acc(list(record), string, maybe(open_ask), int) = maybe(pair(int, string)).
find_ask_acc([], _, _, _) = no.
find_ask_acc([R | Rest], IntentId, Matched, At) = Res :-
    (if R = rec_ask(ask_rec(Id, Kind, Title, Facts, Choices, Waits, ToolIntent)) then
        (if ToolIntent = yes(IntentId) then
            Matched1 = yes(open_ask(Id, Kind, Title, Facts, Choices, Waits, ToolIntent))
         else
            Matched1 = Matched
        ),
        Res = find_ask_acc(Rest, IntentId, Matched1, At + 1)
     else if R = rec_answer(answer_rec(Id, Choice, Text, _Granted)) then
        (if Matched = yes(Open), Open = open_ask(OpenId, _, _, _, _, _, _), OpenId = Id then
            Res = yes(At - format_answer_for_model(Open, Choice, Text))
         else
            Res = find_ask_acc(Rest, IntentId, Matched, At + 1)
        )
     else if R = rec_withdraw(withdraw_rec(Id, Why)) then
        (if Matched = yes(Open), Open = open_ask(OpenId, _, _, _, _, _, _), OpenId = Id then
            Msg = "{\"error\":\"stopped_by_owner: " ++ escape_json_text(Why) ++ "\"}",
            Res = yes(At - Msg)
         else
            Res = find_ask_acc(Rest, IntentId, Matched, At + 1)
        )
     else
        Res = find_ask_acc(Rest, IntentId, Matched, At + 1)
    ).

:- func format_answer_for_model(open_ask, maybe(int), string) = string.
format_answer_for_model(Open, Choice, Text) = Res :-
    Open = open_ask(Id, Kind, _Title, _Facts, Choices, _Waits, _ToolIntent),
    KindStr = ask_kind_string(Kind),
    Base = [pair("question_id", jstr(Id)), pair("kind", jstr(KindStr)), pair("text", jstr(Text))],
    Extra = choice_fields(Choices, Choice),
    Res = write_json_sorted(jobj(Base ++ Extra)).

:- func ask_kind_string(ask_kind) = string.
ask_kind_string(Kind) = Res :-
    (if Kind = ask_choice then Res = "choice" else Res = "permission").

:- func choice_fields(list(pair(string, string)), maybe(int)) = list(pair(string, json)).
choice_fields(_, no) = [].
choice_fields(Choices, yes(Index)) = [pair("choice_number", jnum(int_to_string(Index + 1))) | LabelFields] :-
    (if list_index(Choices, Index) = yes(Label - _) then
        LabelFields = [pair("choice_label", jstr(Label))]
     else
        LabelFields = []
    ).

:- func shortened_for(string, bool, prompt_version) = maybe(string).
shortened_for(Content, ByUser, Version) = Res :-
    (if parse_json_text(Content) = yes(Value) then
        (if Value = jobj(Fields), obj_lookup(Fields, "output") = yes(jstr(Output)),
             string.count_utf8_code_units(Output) > 300 then
            (if shortened_output_text(Output, Fields, ByUser, Version) = yes(Replacement) then
                Fields1 = set_field(Fields, "output", jstr(Replacement)),
                Fields2 = remove_field(Fields1, "omitted_bytes"),
                Res = yes(write_json_sorted(jobj(Fields2)))
             else
                Res = no
            )
         else
            Res = no
        )
     else
        Res = no
    ).

:- func shortened_output_text(string, list(pair(string, json)), bool, prompt_version)
    = maybe(string).
shortened_output_text(Output, Fields, ByUser, Version) = Res :-
    (if obj_lookup(Fields, "omitted_bytes") = yes(jnum(Raw)) then
        (if string.to_int(Raw, Omitted) then
            Res = yes(shortened_output(count_lines(Output),
                string.count_utf8_code_units(Output), yes(Omitted), ByUser, Version))
         else
            Res = no)
     else if obj_lookup(Fields, "omitted_bytes") = no then
        Res = yes(shortened_output(count_lines(Output),
            string.count_utf8_code_units(Output), no, ByUser, Version))
     else if obj_lookup(Fields, "omitted_bytes") = yes(jnull) then
        Res = yes(shortened_output(count_lines(Output),
            string.count_utf8_code_units(Output), no, ByUser, Version))
     else
        Res = no).

% Rust str::lines() counts a trailing newline as a terminator, not an extra
% empty line, and an empty string as zero lines.
:- func count_lines(string) = int.
count_lines(S) = Res :-
    (if S = "" then
        Res = 0
     else
        Chars = string.to_char_list(S),
        N = count_newlines(Chars, 0),
        EndsNl = ends_with_newline(list.reverse(Chars)),
        (if EndsNl = yes then Res = N else Res = N + 1)
    ).

:- func ends_with_newline(list(char)) = bool.
ends_with_newline(Chars) = Res :-
    (if Chars = ['\n' | _] then Res = yes else Res = no).

:- func count_newlines(list(char), int) = int.
count_newlines([], Acc) = Acc.
count_newlines([C | Rest], Acc) = Res :-
    (if C = '\n' then Res = count_newlines(Rest, Acc + 1)
     else Res = count_newlines(Rest, Acc)).

:- func shortened_output(int, int, maybe(int), bool, prompt_version) = string.
shortened_output(Lines, Bytes, Omitted, ByUser, pv_v1) = Res :-
    More = omitted_phrase_v1(Omitted),
    Actor = actor_v1(ByUser),
    Res = "[from Skein: " ++ int_to_string(Lines) ++ " lines, " ++ int_to_string(Bytes)
        ++ " bytes" ++ More ++ ". " ++ Actor ++ " left them out to make room. Read again what you need]".
shortened_output(Lines, Bytes, Omitted, ByUser, pv_v2) = Res :-
    More = omitted_phrase_v2(Omitted),
    Actor = actor_v2(ByUser),
    Res = "[from Skein: " ++ int_to_string(Lines) ++ " lines, " ++ int_to_string(Bytes)
        ++ " bytes" ++ More ++ " omitted by " ++ Actor ++ " to free context. Re-read any needed lines.]".

:- func omitted_phrase_v1(maybe(int)) = string.
omitted_phrase_v1(no) = "".
omitted_phrase_v1(yes(N)) = ", and " ++ int_to_string(N) ++ " bytes you never saw".

:- func omitted_phrase_v2(maybe(int)) = string.
omitted_phrase_v2(no) = "".
omitted_phrase_v2(yes(N)) = ", plus " ++ int_to_string(N) ++ " previously truncated bytes".

:- func actor_v1(bool) = string.
actor_v1(yes) = "The user has".
actor_v1(no) = "Skein has".

:- func actor_v2(bool) = string.
actor_v2(yes) = "the user".
actor_v2(no) = "Skein".

:- func omitted_images(list(string), bool, prompt_version) = string.
omitted_images(Names, ByUser, pv_v1) = Res :-
    Actor = actor_v1(ByUser),
    Res = "\n\n[from Skein: " ++ Actor ++ " left out the pictures that were here, to make room: "
        ++ string.join_list(", ", Names) ++ "]".
omitted_images(Names, ByUser, pv_v2) = Res :-
    Actor = actor_v2(ByUser),
    Res = "\n\n[from Skein: " ++ Actor ++ " omitted the attached images to free context: "
        ++ string.join_list(", ", Names) ++ "]".

:- func undone_changes(string, list(string), prompt_version) = string.
undone_changes(Asked, Files, pv_v1) = Res :-
    Res = "[from Skein, not from the user: what you changed for " ++ quote(Asked)
        ++ " was undone. These files are as they were before that: "
        ++ string.join_list(", ", Files) ++ "]".
undone_changes(Asked, Files, pv_v2) = Res :-
    Res = "[from Skein, not from the user: the file changes from " ++ quote(Asked)
        ++ " were undone. The following files were restored to their previous state: "
        ++ string.join_list(", ", Files) ++ "]".

:- func quote(string) = string.
quote(S) = write_json(jstr(S)).

% ---------------------------------------------------------------------------
% Message rendering (provider::chat::render_checked)

:- func render_messages(string, maybe(string), json, list(record), list(turn),
    prompt_version) = maybe_error(list(json)).
render_messages(BaseUrl, System, Params, Records, Turns, Version) = Res :-
    Bound = model_contains_claude(Params),
    RequiresReasoning = is_deepseek(BaseUrl),
    Changed = changed_index(Turns, Params, System, Bound, Version),
    Short = short_index(Records, Version, Bound),
    Cut = max_int(Changed, Short),
    SystemMsgs = system_messages(System),
    RenderResult = render_turns(Turns, 0, Params, System, Cut, RequiresReasoning, []),
    (if RenderResult = ok(RevOut) then
        Res = ok(SystemMsgs ++ list.reverse(RevOut))
     else if RenderResult = error(E) then
        Res = error(E)
     else
        Res = error("message rendering failed")
    ).

:- func render_turns(list(turn), int, json, maybe(string), int, bool,
    list(json)) = maybe_error(list(json)).
render_turns([], _, _, _, _, _, RevMsgs) = ok(RevMsgs).
render_turns([T | Rest], I, Params, System, Cut, RequiresReasoning, RevMsgs) = Res :-
    (if T = turn_user(Text, Pictures) then
        Msg = user_message(Text, Pictures),
        Res = render_turns(Rest, I + 1, Params, System, Cut, RequiresReasoning, [Msg | RevMsgs])
     else if T = turn_reply(M, Asked) then
        ReplyResult = reply_message(M, Asked, Params, System, I, Cut, RequiresReasoning),
        (if ReplyResult = ok(Msg) then
            Res = render_turns(Rest, I + 1, Params, System, Cut, RequiresReasoning, [Msg | RevMsgs])
         else if ReplyResult = error(E) then
            Res = error(E)
         else
            Res = error("reply rendering failed")
        )
     else if T = turn_answer(C, Content) then
        Msg = answer_message(C, Content),
        Res = render_turns(Rest, I + 1, Params, System, Cut, RequiresReasoning, [Msg | RevMsgs])
     else
        Res = render_turns(Rest, I + 1, Params, System, Cut, RequiresReasoning, RevMsgs)
    ).

:- func text_message(string, string) = json.
text_message(Role, Text) = jobj([
    pair("content", jstr(Text)),
    pair("role", jstr(Role))
]).

:- func is_deepseek(string) = bool.
is_deepseek(BaseUrl) = Res :-
    (if host_of(BaseUrl) = "api.deepseek.com" then Res = yes else Res = no).

:- func system_messages(maybe(string)) = list(json).
system_messages(no) = [].
system_messages(yes(S)) = Res :-
    (if S = "" then Res = [] else Res = [text_message("system", S)]).

:- func user_message(string, list(picture)) = json.
user_message(Text, Pictures) = Res :-
    (if Pictures = [] then
        Res = text_message("user", Text)
     else
        PictureParts = list.condense(map_picture_parts(Pictures)),
        Parts = PictureParts ++ [jobj([pair("text", jstr(Text)), pair("type", jstr("text"))])],
        Res = jobj([
            pair("content", jarr(Parts)),
            pair("role", jstr("user"))
        ])
    ).

:- func map_picture_parts(list(picture)) = list(list(json)).
map_picture_parts([]) = [].
map_picture_parts([P | Rest]) = [[Label, Image] | map_picture_parts(Rest)] :-
    P = picture(Name, Kind, Data),
    Label = jobj([pair("text", jstr("[picture: " ++ Name ++ "]")), pair("type", jstr("text"))]),
    Url = "data:" ++ Kind ++ ";base64," ++ Data,
    Image = jobj([
        pair("image_url", jobj([pair("url", jstr(Url))])),
        pair("type", jstr("image_url"))
    ]).

:- func reply_message(model_reply, maybe(model_request), json, maybe(string), int, int, bool)
    = maybe_error(json).
reply_message(M, Asked, Params, System, Index, Cut, RequiresReasoning) = Res :-
    M = model_reply(_, _, _, _, _, _, _, _, _, _, _, _, _, Text, Calls, Items, _, _, _, _),
    (if Calls = [] then
        Base = [pair("content", jstr(Text)), pair("role", jstr("assistant"))]
     else
        ContentFields = content_fields(Text),
        CallJson = map(tool_call_json, Calls),
        Base = ContentFields ++ [pair("role", jstr("assistant")),
            pair("tool_calls", jarr(CallJson))]
    ),
    (if Asked = yes(Req) then
        Req = model_request(_, _, _, ReqSystem, ReqParams, _, _, _),
        _ReqSystem = ReqSystem,
        (if model_matches(ReqParams, Params) = yes, (Cut < 0 ; Index > Cut) then
            Allowed = yes
         else
            Allowed = no
        )
     else
        Allowed = no
    ),
    (if Allowed = yes then
        ReasoningDetails = filter_reasoning(Items),
        Thought = first_thought(Items),
        ReasoningFields = reasoning_fields(ReasoningDetails, Thought),
        Fields0 = Base ++ ReasoningFields
     else
        Fields0 = Base
    ),
    (if RequiresReasoning = yes,
         has_field(Fields0, "reasoning_content") = no then
        Fields1 = Fields0 ++ [pair("reasoning_content", jstr(""))]
     else
        Fields1 = Fields0
    ),
    Res = ok(jobj(Fields1)).

:- func content_fields(string) = list(pair(string, json)).
content_fields(Text) = Res :-
    (if Text \= "" then Res = [pair("content", jstr(Text))] else Res = []).

:- func model_matches(json, json) = bool.
model_matches(ReqParams, Params) = Res :-
    A = json_lookup(ReqParams, "model"),
    B = json_lookup(Params, "model"),
    (if A = B then Res = yes else Res = no).

:- func request_fits(maybe(string), json, maybe(string), json) = bool.
request_fits(ReqSystem, ReqParams, System, Params) = Res :-
    ToolsA = json_lookup(ReqParams, "tools"),
    ToolsB = json_lookup(Params, "tools"),
    PvA = prompt_version_of(ReqParams),
    PvB = prompt_version_of(Params),
    (if ReqSystem = System, ToolsA = ToolsB, PvA = PvB then Res = yes else Res = no).

:- func reasoning_fields(list(json), maybe(string)) = list(pair(string, json)).
reasoning_fields(Details, Thought) = Res :-
    (if Details \= [] then
        Res = [pair("reasoning_details", jarr(Details))]
     else if Thought = yes(ThoughtText) then
        Res = [pair("reasoning_content", jstr(ThoughtText))]
     else
        Res = []
    ).

:- func changed_index(list(turn), json, maybe(string), bool, prompt_version) = int.
changed_index(Turns, Params, System, yes, Version) = Res :-
    Res = changed_index_acc(Turns, 0, Params, System, Version, -1).
changed_index(_, _, _, no, _) = -1.

:- func changed_index_acc(list(turn), int, json, maybe(string), prompt_version, int) = int.
changed_index_acc([], _, _, _, _, Acc) = Acc.
changed_index_acc([T | Rest], I, Params, System, Version, Acc) = Res :-
    (if T = turn_reply(_M, yes(Req)) then
        Req = model_request(_, _, _, ReqSystem, ReqParams, _, _, _),
        PvA = prompt_version_of(ReqParams),
        PvB = ok(Version),
        (if model_matches(ReqParams, Params) = yes,
             request_fits(ReqSystem, ReqParams, System, Params) = no,
             PvA = PvB then
            Acc1 = I
         else
            Acc1 = Acc
        )
     else
        Acc1 = Acc
    ),
    Res = changed_index_acc(Rest, I + 1, Params, System, Version, Acc1).

:- func short_index(list(record), prompt_version, bool) = int.
short_index(Records, Version, yes) = Res :-
    ShortInfo = last_shortened(Records),
    ShortInfo = ShortIndex - _,
    Prefix = take_records(Records, ShortIndex),
    (if turns_for(Prefix, Version) = ok(Turns), list.length(Turns) > 0 then
        Res = list.length(Turns) - 1
     else
        Res = -1).
short_index(_, _, no) = -1.

:- func model_contains_claude(json) = bool.
model_contains_claude(Params) = Res :-
    (if json_lookup(Params, "model") = yes(jstr(Model)) then
        (if string.sub_string_search(Model, "claude", _) then Res = yes else Res = no)
     else
        Res = no).

:- func host_of(string) = string.
host_of(Url) = Res :-
    Parts = string.split_at_char('/', Url),
    (if list.index0(Parts, 2, Part) then
        NoPort = head_until_colon(string.to_char_list(Part)),
        Trimmed = trim_trailing_dots(list.reverse(NoPort)),
        Res = string.to_lower(string.from_char_list(list.reverse(Trimmed)))
     else
        Res = ""
    ).

:- func head_until_colon(list(char)) = list(char).
head_until_colon([]) = [].
head_until_colon([C | Rest]) = Res :-
    (if char.to_int(C) = 58 then Res = [] else Res = [C | head_until_colon(Rest)]).

:- func trim_trailing_dots(list(char)) = list(char).
trim_trailing_dots([]) = [].
trim_trailing_dots([C | Rest]) = Res :-
    (if char.to_int(C) = 46 then Res = trim_trailing_dots(Rest) else Res = [C | Rest]).

:- func filter_reasoning(list(json)) = list(json).
filter_reasoning([]) = [].
filter_reasoning([V | Rest]) = Res :-
    (if V = jobj(Fields), obj_lookup(Fields, "type") = yes(jstr(Type)),
         string.prefix(Type, "reasoning.") then
        Res = [V | filter_reasoning(Rest)]
     else
        Res = filter_reasoning(Rest)
    ).

:- func first_thought(list(json)) = maybe(string).
first_thought([]) = no.
first_thought([V | Rest]) = Res :-
    (if V = jobj(Fields), obj_lookup(Fields, "type") = yes(jstr("reasoning_content")),
         obj_lookup(Fields, "text") = yes(jstr(Text)) then
        Res = yes(Text)
     else
        Res = first_thought(Rest)
    ).

:- func tool_call_json(tool_call) = json.
tool_call_json(tool_call(Id, Kind, tool_call_function(Name, Arguments))) = jobj([
    pair("function", jobj([
        pair("arguments", jstr(Arguments)),
        pair("name", jstr(Name))
    ])),
    pair("id", jstr(Id)),
    pair("type", jstr(Kind))
]).

:- func answer_message(tool_call, string) = json.
answer_message(tool_call(Id, _Kind, tool_call_function(Name, _Args)), Content) = jobj([
    pair("content", jstr(Content)),
    pair("name", jstr(Name)),
    pair("role", jstr("tool")),
    pair("tool_call_id", jstr(Id))
]).

% ---------------------------------------------------------------------------
% JSON helpers with sorted object keys

write_json_sorted(jnull) = "null".
write_json_sorted(jbool(yes)) = "true".
write_json_sorted(jbool(no)) = "false".
write_json_sorted(jnum(N)) = N.
write_json_sorted(jstr(S)) = write_json(jstr(S)).
write_json_sorted(jarr(Items)) = "[" ++ string.join_list(",", map(write_json_sorted, Items)) ++ "]".
write_json_sorted(jobj(Fields)) = "{" ++ string.join_list(",",
    map(write_sorted_field, sort_fields(Fields))) ++ "}".

:- func write_sorted_field(pair(string, json)) = string.
write_sorted_field(K - V) = write_json(jstr(K)) ++ ":" ++ write_json_sorted(V).

:- func sort_fields(list(pair(string, json))) = list(pair(string, json)).
sort_fields([]) = [].
sort_fields([K - V | Rest]) = insert_sorted(K, V, sort_fields(Rest)).

:- func insert_sorted(string, json, list(pair(string, json))) = list(pair(string, json)).
insert_sorted(K, V, []) = [K - V].
insert_sorted(K, V, [K2 - V2 | Rest]) = Res :-
    (if string_less(K, K2) = yes then
        Res = [K - V, K2 - V2 | Rest]
     else if K = K2 then
        % Last duplicate key wins, matching serde_json::Value.
        Res = [K2 - V2 | Rest]
     else
        Res = [K2 - V2 | insert_sorted(K, V, Rest)]
    ).

:- func string_less(string, string) = bool.
string_less(A, B) = compare_chars(string.to_char_list(A), string.to_char_list(B)).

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
     else
        Res = no
    ).

:- func has_field(list(pair(string, json)), string) = bool.
has_field([], _) = no.
has_field([K - _ | Rest], Key) = Res :-
    (if K = Key then Res = yes else Res = has_field(Rest, Key)).

:- func set_field(list(pair(string, json)), string, json) = list(pair(string, json)).
set_field(Fields, Key, Value) = [Key - Value | remove_field(Fields, Key)].

:- func escape_json_text(string) = string.
escape_json_text(S) = Res :-
    Q = write_json(jstr(S)),
    Len = string.length(Q),
    (if Len >= 2 then Res = string.between(Q, 1, Len - 1) else Res = S).

:- func take_records(list(record), int) = list(record).
take_records(Records, N) = Res :-
    (if N =< 0 then
        Res = []
     else if Records = [R | Rest] then
        Res = [R | take_records(Rest, N - 1)]
     else
        Res = []
    ).

:- func list_index(list(T), int) = maybe(T).
list_index([], _) = no.
list_index([X | Rest], N) = Res :-
    (if N = 0 then Res = yes(X)
     else if N > 0 then Res = list_index(Rest, N - 1)
     else Res = no).

:- func max_int(int, int) = int.
max_int(A, B) = Res :-
    (if A > B then Res = A else Res = B).
