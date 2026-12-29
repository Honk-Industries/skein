:- module policy.
% Pure permission and path rules matching src/sandbox/rules.rs and
% src/role.rs. View validation is fail-closed for the supplied canonical
% paths, but this module does no I/O and does not:
%   - resolve symlinks or canonicalize paths;
%   - check that a directory exists or is a directory;
%   - read passwd or HOME, or filter credential files by existence;
%   - generate or execute platform sandbox profiles;
%   - implement Unicode case folding beyond Mercury's string.to_lower
%     (ASCII case folding matches Rust; some non-ASCII mappings do not).
% Path components are Unix components separated by '/'. Protected and secret
% names remain denied inside writable directories: write_path_forbidden checks
% is_hidden and is_protected independently of any view.write list.
:- interface.

:- import_module bool.
:- import_module list.

:- type check_result
    --->    check_ok
    ;       check_error(string).

:- func skein_folders = list(string).
:- func is_protected(string) = bool.
:- func is_secret(string) = bool.
:- func is_hidden(string) = bool.
:- func is_secret_key(string) = bool.
:- func is_public_key(string) = bool.
:- func is_copy(string) = bool.
:- func begins_no_word(string) = bool.

:- func path_components(string) = list(string).
:- func path_starts_with(string, string) = bool.
:- func intersect_canonical_paths(list(string), list(string)) = list(string).
:- func is_absolute_path(string) = bool.
:- func has_parent_component(string) = bool.
:- func has_control_bytes(string) = bool.
:- func write_path_forbidden(string) = bool.
:- func validate_view(list(string), list(string), list(string), list(string))
    = check_result.

:- implementation.

:- import_module char.
:- import_module int.
:- import_module maybe.
:- import_module string.

:- func protected_names = list(string).
protected_names = [
    "head",
    ".cargo",
    ".husky",
    ".githooks",
    ".claude",
    ".codex",
    ".skein",
    ".agents",
    ".cursor",
    ".gemini",
    ".vscode",
    ".idea",
    ".zed",
    ".devcontainer",
    ".docker",
    ".mcp.json"
].

:- func secret_files = list(string).
secret_files = [
    "env",
    "envrc",
    "netrc",
    "npmrc",
    "pypirc",
    "pgpass",
    "git-credentials",
    "credentials.json"
].

:- func secret_keys = list(string).
secret_keys = ["rsa", "dsa", "ecdsa", "ed25519"].

:- func secret_folders = list(string).
secret_folders = ["ssh", "aws", "gnupg", "hermes", "kube"].

:- func secret_extensions = list(string).
secret_extensions = ["pem", "key", "p12", "pfx"].

:- func copy_marks = list(string).
copy_marks = [
    "bak", "backup", "old", "orig", "original", "copy", "save", "saved",
    "prev", "previous", "tmp", "temp", "swp", "swo", "swn"
].

skein_folders = [".config/skein", ".local/state/skein"].

:- func member_string(string, list(string)) = bool.
member_string(_, []) = no.
member_string(S, [X | Xs]) =
    ( if S = X then yes else member_string(S, Xs) ).

:- func starts_with_char(string, char) = bool.
starts_with_char(S, C) = Result :-
    ( string.to_char_list(S) = [First | _] ->
        Result = ( if First = C then yes else no )
    ; Result = no
    ).

:- func ends_with_char(string, char) = bool.
ends_with_char(S, C) = Result :-
    ( list.reverse(string.to_char_list(S)) = [Last | _] ->
        Result = ( if Last = C then yes else no )
    ; Result = no
    ).

:- func strip_prefix(string, string) = maybe(string).
strip_prefix(S, Prefix) = Result :-
    ( if string.remove_prefix(Prefix, S, Rest) then
        Result = yes(Rest)
    else
        Result = no
    ).

:- func ends_with_suffix(string, string) = bool.
ends_with_suffix(S, Suffix) = Result :-
    ( if string.remove_suffix(S, Suffix, _Rest) then
        Result = yes
    else
        Result = no
    ).

:- func is_editor_prefix_char(char) = bool.
is_editor_prefix_char(C) = Result :-
    Code = char.to_int(C),
    Result = ( if ( Code = 46 ; Code = 35 ) then yes else no ).

:- func trim_editor_prefixes(string) = string.
trim_editor_prefixes(S) =
    string.from_char_list(drop_editor_prefixes(string.to_char_list(S))).

:- func drop_editor_prefixes(list(char)) = list(char).
drop_editor_prefixes([]) = [].
drop_editor_prefixes([C | Cs]) =
    ( if is_editor_prefix_char(C) = yes then
        drop_editor_prefixes(Cs)
    else
        [C | Cs]
    ).

begins_no_word(Rest) = Result :-
    ( string.to_char_list(Rest) = [C | _] ->
        Code = char.to_int(C),
        ( ( Code >= 65, Code =< 90 ; Code >= 97, Code =< 122 ) ->
            Result = no
        ; Result = yes
        )
    ; Result = yes
    ).

:- func strip_first_of(string, list(string)) = maybe(string).
strip_first_of(_, []) = no.
strip_first_of(S, [Prefix | Prefixes]) =
    ( if strip_prefix(S, Prefix) = yes(Rest) then
        yes(Rest)
    else
        strip_first_of(S, Prefixes)
    ).

:- func strip_copy_mark(string) = maybe(string).
strip_copy_mark(Text) = Result :-
    strip_copy_mark_list(Text, copy_marks, Result).

:- pred strip_copy_mark_list(string::in, list(string)::in,
    maybe(string)::out) is det.
strip_copy_mark_list(_, [], no).
strip_copy_mark_list(Text, [Mark | Marks], Result) :-
    ( strip_prefix(Text, Mark) = yes(Rest), begins_no_word(Rest) = yes ->
        Result = yes(Rest)
    ; strip_copy_mark_list(Text, Marks, Result)
    ).

:- func strip_one_ascii_digit(string) = maybe(string).
strip_one_ascii_digit(S) = Result :-
    ( string.to_char_list(S) = [C | Cs] ->
        Code = char.to_int(C),
        ( Code >= 48, Code =< 57 ->
            Result = yes(string.from_char_list(Cs))
        ; Result = no
        )
    ; Result = no
    ).

is_copy(Rest) = Result :-
    Marked = strip_first_of(Rest, ["-", ".", "_", " "]),
    Base = ( Marked = yes(M) -> M ; Rest ),
    FirstTry = strip_first_of(Base, ["~", "#"]),
    ( FirstTry = yes(After0) ->
        After = yes(After0)
    ; Marked = yes(MarkedText) ->
        Word = strip_copy_mark(MarkedText),
        ( Word = yes(WordRest) ->
            After = yes(WordRest)
        ; After = strip_one_ascii_digit(MarkedText)
        )
    ; After = no
    ),
    ( Rest = "" ->
        Result = yes
    ; After = yes(AfterText), begins_no_word(AfterText) = yes ->
        Result = yes
    ; Result = no
    ).

:- func begins_with_secret_file(string) = bool.
begins_with_secret_file(Text) = Result :-
    begins_with_secret_file_list(Text, secret_files, Result).

:- pred begins_with_secret_file_list(string::in, list(string)::in,
    bool::out) is det.
begins_with_secret_file_list(_, [], no).
begins_with_secret_file_list(Text, [Name | Names], Result) :-
    ( strip_prefix(Text, Name) = yes(Rest), begins_no_word(Rest) = yes ->
        Result = yes
    ; begins_with_secret_file_list(Text, Names, Result)
    ).

:- func begins_with_secret_folder(string) = bool.
begins_with_secret_folder(Text) = Result :-
    begins_with_secret_folder_list(Text, secret_folders, Result).

:- pred begins_with_secret_folder_list(string::in, list(string)::in,
    bool::out) is det.
begins_with_secret_folder_list(_, [], no).
begins_with_secret_folder_list(Text, [Name | Names], Result) :-
    ( strip_prefix(Text, Name) = yes(Rest), is_copy(Rest) = yes ->
        Result = yes
    ; begins_with_secret_folder_list(Text, Names, Result)
    ).

:- func begins_with_secret_extension(string) = bool.
begins_with_secret_extension(Text) = Result :-
    begins_with_secret_extension_list(Text, secret_extensions, Result).

:- pred begins_with_secret_extension_list(string::in, list(string)::in,
    bool::out) is det.
begins_with_secret_extension_list(_, [], no).
begins_with_secret_extension_list(Text, [Ext | Exts], Result) :-
    ( strip_prefix(Text, Ext) = yes(Rest), is_copy(Rest) = yes ->
        Result = yes
    ; begins_with_secret_extension_list(Text, Exts, Result)
    ).

is_secret_key(Name) = Result :-
    Lower = string.to_lower(Name),
    Bare = trim_editor_prefixes(Lower),
    ( strip_prefix(Bare, "id_") = yes(Key) ->
        Result = key_matches(Key, secret_keys)
    ; Result = no
    ).

:- func key_matches(string, list(string)) = bool.
key_matches(_, []) = no.
key_matches(Key, [Kind | Kinds]) =
    ( if strip_prefix(Key, Kind) = yes(Rest),
         begins_no_word(Rest) = yes then
        yes
    else
        key_matches(Key, Kinds)
    ).

is_public_key(Name) = Result :-
    Lower = string.to_lower(Name),
    ( is_secret_key(Lower) = yes, ends_with_suffix(Lower, ".pub") = yes ->
        Result = yes
    ; Result = no
    ).

:- func has_secret_extension(string) = bool.
has_secret_extension(Lower) =
    has_secret_extension_chars(string.to_char_list(Lower)).

:- func has_secret_extension_chars(list(char)) = bool.
has_secret_extension_chars([]) = no.
has_secret_extension_chars([C | Cs]) =
    ( if char.to_int(C) = 46 then
        ( if begins_with_secret_extension(string.from_char_list(Cs)) = yes then
            yes
        else
            has_secret_extension_chars(Cs)
        )
    else
        has_secret_extension_chars(Cs)
    ).

is_secret(Name) = Result :-
    Lower = string.to_lower(Name),
    Bare = trim_editor_prefixes(Lower),
    RemovedLen = string.length(Lower) - string.length(Bare),
    ( RemovedLen > 0 ->
        RemovedPrefix = string.left(Lower, RemovedLen),
        HasPeriod = ends_with_char(RemovedPrefix, '.')
    ; HasPeriod = no
    ),
    Folder = strip_prefix(Lower, "."),
    KeyChains = strip_prefix(Lower, "keychains"),
    ( Lower = ".docker" ->
        Result = yes
    ; HasPeriod = yes, begins_with_secret_file(Bare) = yes ->
        Result = yes
    ; Folder = yes(FolderText), begins_with_secret_folder(FolderText) = yes ->
        Result = yes
    ; KeyChains = yes(KeyRest), is_copy(KeyRest) = yes ->
        Result = yes
    ; has_secret_extension(Lower) = yes ->
        Result = yes
    ; is_secret_key(Lower) = yes, is_public_key(Lower) = no ->
        Result = yes
    ; Result = no
    ).

is_protected(Name) = Result :-
    Lower = string.to_lower(Name),
    ( ( is_secret(Lower) = yes ; ends_with_suffix(Lower, ".git") = yes ) ->
        Result = yes
    ; member_string(Lower, protected_names) = yes ->
        Result = yes
    ; Result = no
    ).

:- func lower_names(list(string)) = list(string).
lower_names([]) = [].
lower_names([Name | Names]) =
    [ string.to_lower(Name) | lower_names(Names) ].

:- func init_list(list(string)) = list(string).
init_list([]) = [].
init_list([X | Xs]) =
    ( if Xs = [] then [] else [X | init_list(Xs)] ).

:- func any_secret_name(list(string)) = bool.
any_secret_name([]) = no.
any_secret_name([Name | Names]) =
    ( if is_secret(Name) = yes then yes else any_secret_name(Names) ).

:- func any_secret_key_name(list(string)) = bool.
any_secret_key_name([]) = no.
any_secret_key_name([Name | Names]) =
    ( if is_secret_key(Name) = yes then yes else any_secret_key_name(Names) ).

:- func is_cargo_credentials(string) = bool.
is_cargo_credentials(File) = Result :-
    ( strip_prefix(File, "credentials") = yes(Rest), is_copy(Rest) = yes ->
        Result = yes
    ; strip_prefix(File, "credentials.toml") = yes(Rest), is_copy(Rest) = yes ->
        Result = yes
    ; Result = no
    ).

:- func has_cargo_pair(list(string)) = bool.
has_cargo_pair([]) = no.
has_cargo_pair([_]) = no.
has_cargo_pair([A, B | Rest]) =
    ( if A = ".cargo", is_cargo_credentials(B) = yes then
        yes
    else
        has_cargo_pair([B | Rest])
    ).

is_hidden(Path) = Result :-
    Names = lower_names(path_components(Path)),
    Folders = init_list(Names),
    ( any_secret_name(Names) = yes ->
        Result = yes
    ; any_secret_key_name(Folders) = yes ->
        Result = yes
    ; has_cargo_pair(Names) = yes ->
        Result = yes
    ; Result = no
    ).

:- func filter_path_segments(list(string)) = list(string).
filter_path_segments([]) = [].
filter_path_segments([Seg | Rest]) =
    ( if ( Seg = "" ; Seg = "." ) then
        filter_path_segments(Rest)
    else
        [Seg | filter_path_segments(Rest)]
    ).

:- func drop_first_segment(list(string)) = list(string).
drop_first_segment([]) = [].
drop_first_segment([_ | Rest]) = Rest.

path_components(S) = Result :-
    Segments = string.split_at_char('/', S),
    ( starts_with_char(S, '/') = yes ->
        Result = ["/" | filter_path_segments(drop_first_segment(Segments))]
    ; Segments = ["." | Rest] ->
        Result = ["." | filter_path_segments(Rest)]
    ; Result = filter_path_segments(Segments)
    ).

:- func list_prefix(list(string), list(string)) = bool.
list_prefix([], _) = yes.
list_prefix([_ | _], []) = no.
list_prefix([P | Ps], [X | Xs]) =
    ( if P = X then list_prefix(Ps, Xs) else no ).

path_starts_with(Candidate, Base) =
    list_prefix(path_components(Base), path_components(Candidate)).

:- func covers(list(string), string) = bool.
covers([], _) = no.
covers([Dir | Dirs], Candidate) =
    ( if path_starts_with(Candidate, Dir) = yes then
        yes
    else
        covers(Dirs, Candidate)
    ).

:- func collect_covered(list(string), list(string), list(string)) = list(string).
collect_covered([], _, Acc) = Acc.
collect_covered([Path | Paths], Allowed, Acc) =
    ( if covers(Allowed, Path) = yes, member_string(Path, Acc) = no then
        collect_covered(Paths, Allowed, [Path | Acc])
    else
        collect_covered(Paths, Allowed, Acc)
    ).

intersect_canonical_paths(Parent, Specialist) = Result :-
    Acc1 = collect_covered(Parent, Specialist, []),
    Acc2 = collect_covered(Specialist, Parent, Acc1),
    Result = list.reverse(Acc2).

is_absolute_path(Path) = starts_with_char(Path, '/').

has_parent_component(Path) =
    member_string("..", path_components(Path)).

has_control_bytes(Path) = Result :-
    Chars = string.to_char_list(Path),
    Result = has_control_chars(Chars).

:- func has_control_chars(list(char)) = bool.
has_control_chars([]) = no.
has_control_chars([C | Cs]) =
    ( if ( char.to_int(C) =< 31 ; char.to_int(C) = 127 ) then
        yes
    else
        has_control_chars(Cs)
    ).

:- func any_protected_component(list(string)) = bool.
any_protected_component([]) = no.
any_protected_component([Name | Names]) =
    ( if is_protected(Name) = yes then
        yes
    else
        any_protected_component(Names)
    ).

write_path_forbidden(Path) = Result :-
    ( is_hidden(Path) = yes ->
        Result = yes
    ; any_protected_component(path_components(Path)) = yes ->
        Result = yes
    ; Result = no
    ).

:- func join_home(string, string) = string.
join_home(Home, Folder) = Result :-
    ( ends_with_char(Home, '/') = yes ->
        Result = Home ++ Folder
    ; Result = Home ++ "/" ++ Folder
    ).

:- func own_folders_for(list(string)) = list(string).
own_folders_for(Homes) = own_for_homes(Homes).

:- func own_for_homes(list(string)) = list(string).
own_for_homes([]) = [].
own_for_homes([Home | Homes]) =
    [ join_home(Home, ".config/skein"),
      join_home(Home, ".local/state/skein")
    | own_for_homes(Homes) ].

:- func home_exposes_home(list(string), string) = bool.
home_exposes_home([], _) = no.
home_exposes_home([Home | Homes], Real) =
    ( if path_starts_with(Home, Real) = yes then
        yes
    else
        home_exposes_home(Homes, Real)
    ).

:- func path_is_in_skein(list(string), string) = bool.
path_is_in_skein([], _) = no.
path_is_in_skein([Own | Owns], Real) =
    ( if path_starts_with(Real, Own) = yes then
        yes
    else
        path_is_in_skein(Owns, Real)
    ).

:- func contains_any(list(string), string) = bool.
contains_any([], _) = no.
contains_any([Protected | Protecteds], Write) =
    ( if path_starts_with(Protected, Write) = yes then
        yes
    else
        contains_any(Protecteds, Write)
    ).

:- func validate_read_list(list(string), list(string), list(string)) = check_result.
validate_read_list([], _, _) = check_ok.
validate_read_list([Folder | Folders], Homes, Own) = Result :-
    ( Folder = "" ->
        Result = check_error("view.read must contain at least one absolute path")
    ; is_absolute_path(Folder) = no ->
        Result = check_error("view.read must contain at least one absolute path")
    ; has_control_bytes(Folder) = yes ->
        Result = check_error("view directory \"" ++ Folder
            ++ "\" contains control characters")
    ; has_parent_component(Folder) = yes ->
        Result = check_error("view directory \"" ++ Folder
            ++ "\" contains a parent traversal component")
    ; path_starts_with(Folder, "/System/Volumes") = yes ->
        Result = check_error("view directory \"" ++ Folder
            ++ "\": use its canonical path")
    ; home_exposes_home(Homes, Folder) = yes ->
        Result = check_error("view directory \"" ++ Folder
            ++ "\" would expose the entire home directory")
    ; path_is_in_skein(Own, Folder) = yes ->
        Result = check_error("view directory \"" ++ Folder
            ++ "\" contains Skein's keys and threads")
    ; Result = validate_read_list(Folders, Homes, Own)
    ).

:- func inside_any_read(list(string), string) = bool.
inside_any_read([], _) = no.
inside_any_read([Read | Reads], Write) =
    ( if path_starts_with(Write, Read) = yes then
        yes
    else
        inside_any_read(Reads, Write)
    ).

:- func validate_write_list(list(string), list(string), list(string),
    list(string)) = check_result.
validate_write_list([], _, _, _) = check_ok.
validate_write_list([Folder | Folders], Reads, Own, Keys) = Result :-
    ( Folder = "" ->
        Result = check_error("view.write contains an empty path")
    ; is_absolute_path(Folder) = no ->
        Result = check_error("view.write contains \"" ++ Folder
            ++ "\", which is not inside a directory listed in view.read")
    ; has_control_bytes(Folder) = yes ->
        Result = check_error("view directory \"" ++ Folder
            ++ "\" contains control characters")
    ; has_parent_component(Folder) = yes ->
        Result = check_error("view directory \"" ++ Folder
            ++ "\" contains a parent traversal component")
    ; path_starts_with(Folder, "/System/Volumes") = yes ->
        Result = check_error("view directory \"" ++ Folder
            ++ "\": use its canonical path")
    ; inside_any_read(Reads, Folder) = no ->
        Result = check_error("view.write contains \"" ++ Folder
            ++ "\", which is not inside a directory listed in view.read")
    ; contains_any(Own ++ Keys, Folder) = yes ->
        Result = check_error("view.write: \"" ++ Folder
            ++ "\" contains a path that commands must not access")
    ; Result = validate_write_list(Folders, Reads, Own, Keys)
    ).

:- func validate_homes(list(string)) = check_result.
validate_homes([]) = check_ok.
validate_homes([Home | Homes]) = Result :-
    ( Home = "" ->
        Result = check_error("home directory is not a valid path: \"\"")
    ; is_absolute_path(Home) = no ->
        Result = check_error("home directory is not a valid path: \""
            ++ Home ++ "\"")
    ; has_control_bytes(Home) = yes ->
        Result = check_error("home directory is not a valid path: \""
            ++ Home ++ "\"")
    ; has_parent_component(Home) = yes ->
        Result = check_error("home directory is not a valid path: \""
            ++ Home ++ "\"")
    ; Result = validate_homes(Homes)
    ).

validate_view(Reads, Writes, Homes, Keys) = Result :-
    Own = own_folders_for(Homes),
    HomesResult = validate_homes(Homes),
    ( HomesResult = check_error(E) ->
        Result = check_error(E)
    ; Reads = [] ->
        Result = check_error("view.read must contain at least one absolute path")
    ; ReadResult = validate_read_list(Reads, Homes, Own),
        ( ReadResult = check_error(E) ->
            Result = check_error(E)
        ; Result = validate_write_list(Writes, Reads, Own, Keys)
        )
    ).
