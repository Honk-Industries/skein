% Journal replay and record validation matching Thread::check/push_checked.

:- module replay.

:- interface.

:- import_module bool.
:- import_module list.
:- import_module maybe.
:- import_module pair.

:- import_module records.

:- type replay_frame
    --->    replay_frame(int, maybe(int), string, record).
                % seq, at, sha, record

:- type replay_tail
    --->    replay_clean
    ;       replay_torn(int, string)
    ;       replay_corrupt(int, string)
    ;       replay_stream_error(string).

:- type replay_error
    --->    replay_missing_open
    ;       replay_malformed_thread_id(string)
    ;       replay_unsupported_renderer(int)
    ;       replay_second_open
    ;       replay_duplicate_effect_id(string)
    ;       replay_receipt_without_matching_intent(string)
    ;       replay_empty_question_id
    ;       replay_duplicate_question_id(string)
    ;       replay_second_question
    ;       replay_empty_question_title
    ;       replay_permission_needs_choices
    ;       replay_stale_question(string)
    ;       replay_stale_question_mismatch(string, string)
    ;       replay_invalid_choice(int, int)
    ;       replay_permission_requires_choice
    ;       replay_empty_answer
    ;       replay_tail_corrupt(string)
    ;       replay_stream_error(string).

:- type effect_kind
    --->    effect_model
    ;       effect_tool
    ;       effect_search
    ;       effect_renewal.

:- type effect_state
    --->    effect_state(string, effect_kind, bool).

:- type open_ask
    --->    open_ask(
                string,                     % id
                ask_kind,                   % kind
                string,                     % title
                list(pair(string, string)), % facts
                list(pair(string, string)), % choices
                string,                     % waits
                maybe(string)               % tool_intent_id
            ).

:- type replay_state
    --->    replay_state(
                list(record),               % records in order
                list(string),               % frame hashes in order
                list(maybe(int)),           % frame times in order
                list(effect_state),         % effects in insertion order
                list(string),               % seen question ids
                maybe(open_ask)             % active question
            ).

:- type next_step
    --->    next_wait
    ;       next_wait_answer
    ;       next_call_model
    ;       next_run_tools(list(tool_call)).

:- type replay_result
    --->    replay_ok(replay_state, replay_tail)
    ;       replay_bad(replay_error).

:- type add_result
    --->    add_ok(replay_state)
    ;       add_error(replay_error).

:- func initial_state = replay_state.

:- func add_record(replay_state, record) = add_result.

:- func replay_frames(list(replay_frame), replay_tail) = replay_result.

% Replay the valid prefix even when a record or tail is damaged, matching
% `skein show -j`'s damaged state. The second component is the damage detail
% when the thread is not clean.
:- func replay_frames_partial(list(replay_frame), replay_tail)
    = pair(replay_state, maybe(string)).

:- func replay_error_message(replay_error) = string.

:- func state_records(replay_state) = list(record).
:- func state_shas(replay_state) = list(string).
:- func state_times(replay_state) = list(maybe(int)).
:- func state_effects(replay_state) = list(effect_state).
:- func state_seen_asks(replay_state) = list(string).
:- func state_open_ask(replay_state) = maybe(open_ask).

:- func thread_id(replay_state) = string.
:- func thread_role(replay_state) = maybe(string).
:- func thread_terms(replay_state) = maybe(terms).
:- func open_effects(replay_state) = list(string).
:- func is_open(replay_state, string) = bool.
:- func has_effect(replay_state, string) = bool.
:- func has_ask(replay_state, string) = bool.
:- func awaits_reply(replay_state) = bool.
:- func last_call_unanswered(replay_state) = bool.
:- func next_step(replay_state) = next_step.
:- func turn_starts(replay_state) = list(int).
:- func current_turn_counts(replay_state) = pair(int, int).

:- implementation.

:- import_module char.
:- import_module int.
:- import_module string.

% ---------------------------------------------------------------------------
% State accessors

initial_state = replay_state([], [], [], [], [], no).

state_records(replay_state(R, _, _, _, _, _)) = R.
state_shas(replay_state(_, S, _, _, _, _)) = S.
state_times(replay_state(_, _, T, _, _, _)) = T.
state_effects(replay_state(_, _, _, E, _, _)) = E.
state_seen_asks(replay_state(_, _, _, _, A, _)) = A.
state_open_ask(replay_state(_, _, _, _, _, A)) = A.

thread_id(State) = Res :-
    (if state_records(State) = [rec_open(open_rec(Thread, _, _, _, _, _)) | _] then
        Res = Thread
     else
        Res = "").

thread_role(State) = Res :-
    (if state_records(State) = [rec_open(open_rec(_, _, _, Role, _, _)) | _] then
        Res = Role
     else
        Res = no).

thread_terms(State) = find_last_terms(state_records(State)).

:- func find_last_terms(list(record)) = maybe(terms).
find_last_terms(Records) = Res :-
    (if Records = [] then
        Res = no
     else if Records = [rec_terms(T) | Rest] then
        (if find_last_terms(Rest) = no then Res = yes(T) else find_last_terms(Rest) = Res)
     else if Records = [_ | Rest] then
        Res = find_last_terms(Rest)
     else
        Res = no).

:- func snoc(list(T), T) = list(T).
snoc(L, X) = L ++ [X].

:- func find_effect(list(effect_state), string) = maybe(effect_state).
find_effect([], _) = no.
find_effect([E | Rest], Id) = Res :-
    E = effect_state(EffectId, _, _),
    (if EffectId = Id then Res = yes(E) else Res = find_effect(Rest, Id)).

:- func mark_effect_done(list(effect_state), string) = list(effect_state).
mark_effect_done([], _) = [].
mark_effect_done([E | Rest], Id) = Res :-
    E = effect_state(EffectId, Kind, _),
    (if EffectId = Id then
        Res = [effect_state(EffectId, Kind, yes) | Rest]
     else
        Res = [E | mark_effect_done(Rest, Id)]).

:- func effect_kind(effect) = effect_kind.
effect_kind(eff_model(_)) = effect_model.
effect_kind(eff_tool(_)) = effect_tool.
effect_kind(eff_search(_)) = effect_search.
effect_kind(eff_renewal(_)) = effect_renewal.

:- func outcome_fits(effect_kind, outcome) = bool.
outcome_fits(Kind, Outcome) = Res :-
    (if (Kind = effect_model, Outcome = out_model(_)) ;
        (Kind = effect_tool, Outcome = out_tool(_)) ;
        (Kind = effect_search, Outcome = out_search(_)) ;
        (Kind = effect_renewal, Outcome = out_renewal(_, _)) then
        Res = yes
     else
        Res = no).

% ---------------------------------------------------------------------------
% Validation and state transition

:- type check_result
    --->    check_ok
    ;       check_error(replay_error).

:- func check_record(replay_state, record) = check_result.
check_record(State, Record) = Res :-
    State = replay_state(Records, _, _, Effects, SeenAsks, ActiveAsk),
    (if Records = [] then
        (if Record = rec_open(open_rec(Thread, Renderer, _, _, _, _)) then
            (if valid_thread_id(Thread) = no then
                Res = check_error(replay_malformed_thread_id(Thread))
             else if Renderer \= 1 then
                Res = check_error(replay_unsupported_renderer(Renderer))
             else
                Res = check_ok)
         else
            Res = check_error(replay_missing_open))
     else if Record = rec_open(_) then
        Res = check_error(replay_second_open)
     else
        check_record_body(Record, Effects, SeenAsks, ActiveAsk) = Res).

:- func valid_thread_id(string) = bool.
valid_thread_id(Id) = Res :-
    (if Id = "" then
        Res = yes
     else if string.length(Id) = 32 then
        valid_thread_chars(string.to_char_list(Id)) = Res
     else
        Res = no).

:- func valid_thread_chars(list(char)) = bool.
valid_thread_chars([]) = yes.
valid_thread_chars([C | Rest]) = Res :-
    N = char.to_int(C),
    (if ((N >= 48, N =< 57) ; (N >= 97, N =< 102)) then
        Res = valid_thread_chars(Rest)
     else
        Res = no).

:- func check_record_body(record, list(effect_state), list(string), maybe(open_ask)) = check_result.
check_record_body(Record, Effects, SeenAsks, ActiveAsk) = Res :-
    (if Record = rec_intent(intent_rec(Id, _)) then
        (if find_effect(Effects, Id) = yes(_) then
            Res = check_error(replay_duplicate_effect_id(Id))
         else
            Res = check_ok)
     else if Record = rec_receipt(receipt_rec(Id, _, Outcome)) then
        (if find_effect(Effects, Id) = yes(effect_state(_, Kind, Done)) then
            (if Done = yes then
                Res = check_error(replay_receipt_without_matching_intent(Id))
             else if outcome_fits(Kind, Outcome) = no then
                Res = check_error(replay_receipt_without_matching_intent(Id))
             else
                Res = check_ok)
         else
            Res = check_error(replay_receipt_without_matching_intent(Id)))
     else if Record = rec_ask(ask_rec(Id, Kind, Title, _, Choices, _, _)) then
        (if string.strip(Id) = "" then
            Res = check_error(replay_empty_question_id)
         else if list.member(Id, SeenAsks) then
            Res = check_error(replay_duplicate_question_id(Id))
         else if ActiveAsk = yes(_) then
            Res = check_error(replay_second_question)
         else if string.strip(Title) = "" then
            Res = check_error(replay_empty_question_title)
         else if Kind = ask_permission, Choices = [] then
            Res = check_error(replay_permission_needs_choices)
         else
            Res = check_ok)
     else if Record = rec_answer(answer_rec(Id, Choice, Text, _)) then
        (if ActiveAsk = no then
            Res = check_error(replay_stale_question(Id))
         else if ActiveAsk = yes(open_ask(OpenId, OpenKind, _, _, OpenChoices, _, _)) then
            (if OpenId \= Id then
                Res = check_error(replay_stale_question_mismatch(Id, OpenId))
             else if Choice = yes(Index) then
                (if Index < 0 ; Index >= list.length(OpenChoices) then
                    Res = check_error(replay_invalid_choice(Index + 1, list.length(OpenChoices)))
                 else
                    Res = check_ok)
             else if OpenKind = ask_permission then
                Res = check_error(replay_permission_requires_choice)
             else if string.strip(Text) = "" then
                Res = check_error(replay_empty_answer)
             else
                Res = check_ok)
         else
            Res = check_error(replay_stale_question(Id)))
     else if Record = rec_withdraw(withdraw_rec(Id, _)) then
        (if ActiveAsk = no then
            Res = check_error(replay_stale_question(Id))
         else if ActiveAsk = yes(open_ask(OpenId, _, _, _, _, _, _)) then
            (if OpenId \= Id then
                Res = check_error(replay_stale_question_mismatch(Id, OpenId))
             else
                Res = check_ok)
         else
            Res = check_error(replay_stale_question(Id)))
     else
        Res = check_ok).

:- func push_checked(replay_state, record, string, maybe(int)) = replay_state.
push_checked(State, Record, Sha, At) = NewState :-
    State = replay_state(Records, Shas, Times, Effects, SeenAsks, ActiveAsk),
    (if Record = rec_intent(intent_rec(Id, Effect)) then
        Effects1 = snoc(Effects, effect_state(Id, effect_kind(Effect), no)),
        Seen1 = SeenAsks,
        Active1 = ActiveAsk
     else if Record = rec_receipt(receipt_rec(Id, _, _)) then
        Effects1 = mark_effect_done(Effects, Id),
        Seen1 = SeenAsks,
        Active1 = ActiveAsk
     else if Record = rec_ask(ask_rec(Id, Kind, Title, Facts, Choices, Waits, ToolIntent)) then
        Effects1 = Effects,
        Seen1 = snoc(SeenAsks, Id),
        Active1 = yes(open_ask(Id, Kind, Title, Facts, Choices, Waits, ToolIntent))
     else if Record = rec_answer(_) then
        Effects1 = Effects,
        Seen1 = SeenAsks,
        Active1 = no
     else if Record = rec_withdraw(_) then
        Effects1 = Effects,
        Seen1 = SeenAsks,
        Active1 = no
     else
        Effects1 = Effects,
        Seen1 = SeenAsks,
        Active1 = ActiveAsk),
    NewState = replay_state(snoc(Records, Record), snoc(Shas, Sha),
        snoc(Times, At), Effects1, Seen1, Active1).

add_record(State, Record) = Res :-
    ( check_record(State, Record) = check_ok ->
        Res = add_ok(push_checked(State, Record, "", no))
    ; check_record(State, Record) = check_error(E) ->
        Res = add_error(E)
    ; Res = add_error(replay_missing_open)).

% ---------------------------------------------------------------------------
% Replay entry point

replay_frames(Frames, Tail) = Res :-
    (if Tail = replay_corrupt(_, Detail) then
        Res = replay_bad(replay_tail_corrupt(Detail))
     else if Tail = replay_stream_error(Detail) then
        Res = replay_bad(replay_stream_error(Detail))
     else
        replay_frames_ok(Frames, initial_state, Tail, Res)).

:- pred replay_frames_ok(list(replay_frame)::in, replay_state::in, replay_tail::in,
    replay_result::out) is det.
replay_frames_ok([], State, Tail, Res) :-
    Res = replay_ok(State, Tail).
replay_frames_ok([Frame | Rest], State, Tail, Res) :-
    Frame = replay_frame(_, At, Sha, Record),
    ( check_record(State, Record) = check_ok ->
        Next = push_checked(State, Record, Sha, At),
        replay_frames_ok(Rest, Next, Tail, Res)
    ; check_record(State, Record) = check_error(E) ->
        Res = replay_bad(E)
    ; Res = replay_bad(replay_missing_open)).

replay_frames_partial(Frames, Tail) = Res :-
    replay_frames_partial_acc(Frames, initial_state, Tail, Res).

:- pred replay_frames_partial_acc(list(replay_frame)::in, replay_state::in,
    replay_tail::in, pair(replay_state, maybe(string))::out) is det.
replay_frames_partial_acc([], State, Tail, State - Damage) :-
    (if Tail = replay_clean then
        Damage = no
     else if Tail = replay_torn(_, Detail) then
        Damage = yes(Detail)
     else if Tail = replay_corrupt(_, Detail) then
        Damage = yes(Detail)
     else if Tail = replay_stream_error(Detail) then
        Damage = yes(Detail)
     else
        Damage = no
    ).
replay_frames_partial_acc([Frame | Rest], State, Tail, Res) :-
    Frame = replay_frame(Seq, At, Sha, Record),
    ( check_record(State, Record) = check_ok ->
        Next = push_checked(State, Record, Sha, At),
        replay_frames_partial_acc(Rest, Next, Tail, Res)
    ; check_record(State, Record) = check_error(E) ->
        Msg = "refused_corruption: record " ++ int_to_string(Seq) ++ ": "
            ++ replay_error_message(E),
        Res = State - yes(Msg)
    ; Res = State - yes("refused_corruption: missing open record")
    ).

% ---------------------------------------------------------------------------
% Derived state

open_effects(State) = Res :-
    Records = state_records(State),
    Effects = state_effects(State),
    open_effects_loop(Records, Effects, [], RevIds),
    Res = list.reverse(RevIds).

:- pred open_effects_loop(list(record)::in, list(effect_state)::in,
    list(string)::in, list(string)::out) is det.
open_effects_loop([], _, Acc, Acc).
open_effects_loop([Record | Rest], Effects, Acc, Out) :-
    (if Record = rec_intent(intent_rec(Id, _)),
         find_effect(Effects, Id) = yes(effect_state(_, _, no)) then
        open_effects_loop(Rest, Effects, [Id | Acc], Out)
     else
        open_effects_loop(Rest, Effects, Acc, Out)).

is_open(State, Id) = Res :-
    (if find_effect(state_effects(State), Id) = yes(effect_state(_, _, Done)) then
        Res = (if Done = no then yes else no)
     else
        Res = no).

has_effect(State, Id) = Res :-
    (if find_effect(state_effects(State), Id) = yes(_) then Res = yes else Res = no).

has_ask(State, Id) = Res :-
    (if list.member(Id, state_seen_asks(State)) then Res = yes else Res = no).

awaits_reply(State) = Res :-
    Records = state_records(State),
    (if last_intent(Records) = yes(Id - Effect) then
        (if Effect = eff_model(Model), model_request_may_cost(Model) = yes,
             is_open(State, Id) = yes then
            Res = yes
         else
            Res = no)
     else
        Res = no).

:- func last_intent(list(record)) = maybe(pair(string, effect)).
:- func last_intent_rev(list(record)) = maybe(pair(string, effect)).
last_intent(Records) = last_intent_rev(list.reverse(Records)).
last_intent_rev(Records) = Res :-
    (if Records = [] then
        Res = no
     else if Records = [rec_intent(intent_rec(Id, Effect)) | _] then
        Res = yes(Id - Effect)
     else if Records = [_ | Rest] then
        Res = last_intent_rev(Rest)
     else
        Res = no).

:- func last_call_unanswered_rev(list(record)) = bool.
last_call_unanswered(State) = last_call_unanswered_rev(list.reverse(state_records(State))).
last_call_unanswered_rev(Records) = Res :-
    (if Records = [] then
        Res = no
     else if Records = [rec_say(_) | _] then
        Res = no
     else if Records = [rec_intent(intent_rec(_, eff_model(_))) | _] then
        Res = yes
     else if Records = [rec_receipt(receipt_rec(_, _, out_model(Reply))) | _] then
        Res = (if reply_status_of(Reply) = reply_completed ;
                  reply_status_of(Reply) = reply_not_sent then no else yes)
     else if Records = [_ | Rest] then
        Res = last_call_unanswered_rev(Rest)
     else
        Res = no).

:- func reply_status_of(model_reply) = reply_status.
reply_status_of(model_reply(Status, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _)) =
    Status.

:- func reply_tool_calls_of(model_reply) = list(tool_call).
reply_tool_calls_of(model_reply(_, _, _, _, _, _, _, _, _, _, _, _, _, _, Calls, _, _, _, _, _)) =
    Calls.

:- type reach
    --->    reach(string, list(string), list(string)).

:- func terms_reach(terms) = reach.
terms_reach(terms(Folder, _, _, Reads, Writes, _, _, _, _, _, _, _, _, _)) =
    reach(Folder, Reads, Writes).

:- func maybe_terms_reach(maybe(terms)) = maybe(reach).
maybe_terms_reach(no) = no.
maybe_terms_reach(yes(T)) = yes(terms_reach(T)).

next_step(State) = Res :-
    (if state_open_ask(State) = yes(_) then
        Res = next_wait_answer
     else
        next_scan(reverse_indexed(state_records(State)), State) = Res).

:- func reverse_indexed(list(record)) = list(pair(int, record)).
reverse_indexed(Records) = indexed_acc(Records, 0, []).

:- func indexed_acc(list(record), int, list(pair(int, record))) = list(pair(int, record)).
indexed_acc([], _, Acc) = Acc.
indexed_acc([R | Rest], I, Acc) = indexed_acc(Rest, I + 1, [I - R | Acc]).

:- func next_scan(list(pair(int, record)), replay_state) = next_step.
next_scan([], _) = next_wait.
next_scan([I - Record | Rest], State) = Res :-
    (if Record = rec_say(_) then
        Res = next_call_model
     else if Record = rec_receipt(receipt_rec(_, _, out_model(Reply))),
              reply_status_of(Reply) = reply_completed then
        (if reply_tool_calls_of(Reply) = [] then
            Res = next_wait
         else
            Records = state_records(State),
            ThenTerms = last_terms_in(take_list(I, Records)),
            (if maybe_terms_reach(ThenTerms) \= maybe_terms_reach(thread_terms(State)) then
                Res = next_call_model
             else
                After = drop_list(I + 1, Records),
                Pending = pending_calls(reply_tool_calls_of(Reply), After),
                (if Pending = [] then Res = next_call_model
                 else Res = next_run_tools(Pending))
            )
        )
     else
        Res = next_scan(Rest, State)).

:- func take_list(int, list(T)) = list(T).
take_list(N, List) = Res :-
    (if N =< 0 then Res = []
     else if List = [H | T] then Res = [H | take_list(N - 1, T)]
     else Res = []).

:- func drop_list(int, list(T)) = list(T).
drop_list(N, List) = Res :-
    (if N =< 0 then Res = List
     else if List = [_ | T] then Res = drop_list(N - 1, T)
     else Res = []).

:- func last_terms_in(list(record)) = maybe(terms).
:- func last_terms_rev(list(record)) = maybe(terms).
last_terms_in(Records) = last_terms_rev(list.reverse(Records)).
last_terms_rev(Records) = Res :-
    (if Records = [] then
        Res = no
     else if Records = [rec_terms(T) | _] then
        Res = yes(T)
     else if Records = [_ | Rest] then
        Res = last_terms_rev(Rest)
     else
        Res = no).

:- func pending_calls(list(tool_call), list(record)) = list(tool_call).
pending_calls([], _) = [].
pending_calls([Call | Rest], After) = Res :-
    Call = tool_call(CallId, _, _),
    (if has_tool_intent(After, CallId) = yes then
        Res = pending_calls(Rest, After)
     else
        Res = [Call | pending_calls(Rest, After)]).

:- func has_tool_intent(list(record), string) = bool.
has_tool_intent(After, CallId) = Res :-
    Answers = answers_records(After),
    (if list.member(Intent, Answers),
         Intent = rec_intent(intent_rec(_, eff_tool(tool_call(CallId, _, _)))) then
        Res = yes
     else
        Res = no).

:- func answers_records(list(record)) = list(record).
answers_records([]) = [].
answers_records([R | Rest]) = Res :-
    (if R = rec_say(_) then
        Res = []
     else if R = rec_receipt(receipt_rec(_, _, out_model(Reply))),
              reply_status_of(Reply) \= reply_completed then
        Res = []
     else
        Res = [R | answers_records(Rest)]).

turn_starts(State) = Res :-
    turn_starts_loop(state_records(State), 0, no, [], RevOut),
    Res = list.reverse(RevOut).

:- pred turn_starts_loop(list(record)::in, int::in, bool::in,
    list(int)::in, list(int)::out) is det.
turn_starts_loop([], _, _, Acc, Acc).
turn_starts_loop([Record | Rest], Index, Answered, Acc, Out) :-
    (if Record = rec_receipt(receipt_rec(_, _, out_model(Reply))) then
        Answered1 = (if reply_status_of(Reply) = reply_completed,
                         reply_tool_calls_of(Reply) = [] then yes else no),
        turn_starts_loop(Rest, Index + 1, Answered1, Acc, Out)
     else if Record = rec_say(say_rec(_, _, _, _, Note, _, _, _)) then
        (if Note = no ; Answered = yes then
            turn_starts_loop(Rest, Index + 1, no, [Index | Acc], Out)
         else
            turn_starts_loop(Rest, Index + 1, no, Acc, Out))
     else
        turn_starts_loop(Rest, Index + 1, Answered, Acc, Out)).

current_turn_counts(State) = Res :-
    Starts = turn_starts(State),
    Start = (if Starts = [] then 0 else last_int(Starts)),
    Slice = drop_list(Start, state_records(State)),
    counts_loop(Slice, Slice, 0, 0, Req, Tool),
    Res = Req - Tool.

:- func last_int(list(int)) = int.
last_int(List) = Res :-
    (if List = [] then Res = 0
     else if List = [X] then Res = X
     else if List = [_ | Rest] then Res = last_int(Rest)
     else Res = 0).

:- pred counts_loop(list(record)::in, list(record)::in, int::in, int::in,
    int::out, int::out) is det.
counts_loop([], _, Req, Tool, Req, Tool).
counts_loop([Record | Rest], Slice, Req, Tool, OutReq, OutTool) :-
    (if Record = rec_intent(intent_rec(Id, eff_model(_))) then
        (if was_not_sent(Id, Slice) = yes then
            counts_loop(Rest, Slice, Req, Tool, OutReq, OutTool)
         else
            counts_loop(Rest, Slice, sat_u32(Req + 1), Tool, OutReq, OutTool))
     else if Record = rec_intent(intent_rec(_, eff_tool(_))) then
        counts_loop(Rest, Slice, Req, sat_u32(Tool + 1), OutReq, OutTool)
     else
        counts_loop(Rest, Slice, Req, Tool, OutReq, OutTool)).

:- func sat_u32(int) = int.
sat_u32(N) = (if N > 4294967295 then 4294967295 else N).

:- func was_not_sent(string, list(record)) = bool.
was_not_sent(Id, Records) = Res :-
    (if list.member(R, Records),
         R = rec_receipt(receipt_rec(Id, _, out_model(Reply))),
         reply_status_of(Reply) = reply_not_sent then
        Res = yes
     else
        Res = no).

% ---------------------------------------------------------------------------
% Error text

replay_error_message(replay_missing_open) = "journal does not start with open".
replay_error_message(replay_malformed_thread_id(Id)) =
    "malformed thread id: " ++ Id.
replay_error_message(replay_unsupported_renderer(N)) =
    "unsupported renderer version " ++ int_to_string(N).
replay_error_message(replay_second_open) = "second open record".
replay_error_message(replay_duplicate_effect_id(Id)) =
    "duplicate effect id rejected: " ++ Id.
replay_error_message(replay_receipt_without_matching_intent(Id)) =
    "receipt without a matching open intent: " ++ Id.
replay_error_message(replay_empty_question_id) = "question id must not be empty".
replay_error_message(replay_duplicate_question_id(Id)) =
    "duplicate question id rejected: " ++ Id.
replay_error_message(replay_second_question) =
    "cannot open a second question while another is unanswered".
replay_error_message(replay_empty_question_title) = "question title must not be empty".
replay_error_message(replay_permission_needs_choices) =
    "permission request must provide explicit numbered choices".
replay_error_message(replay_stale_question(Id)) =
    "stale_question: question " ++ Id ++ " is not open".
replay_error_message(replay_stale_question_mismatch(Id, OpenId)) =
    "stale_question: question " ++ Id ++ " does not match the open question " ++ OpenId.
replay_error_message(replay_invalid_choice(Option, Count)) =
    "invalid_choice: option " ++ int_to_string(Option) ++ " does not exist (1..=" ++
    int_to_string(Count) ++ ")".
replay_error_message(replay_permission_requires_choice) =
    "permission_requires_choice: permission requests require an explicit numbered choice; free text cannot grant consent".
replay_error_message(replay_empty_answer) =
    "empty_answer: provide a numbered choice or non-empty text".
replay_error_message(replay_tail_corrupt(Detail)) =
    "journal tail is corrupt: " ++ Detail.
replay_error_message(replay_stream_error(Detail)) =
    "journal stream error: " ++ Detail.
