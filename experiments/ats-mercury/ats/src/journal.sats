#include "share/atspre_staload.hats"

(* Read journal.hlog and write a SKIPC1 stream to [out]. Returns 0 on success. *)
fun journal_stream_dir(dir: string, out: FILEref): int

(* Append one JSON record from [record_path] to the thread in [dir]. *)
fun journal_append_file(dir: string, record_path: string): int

(* Verify earlier records, refuse corruption, truncate a torn tail. *)
fun journal_recover_dir(dir: string): int

(* Print a deterministic summary of a frame file. layout is "v1" or "v2". *)
fun frame_check_file(path: string, layout: string, out: FILEref): int

(* Lowercase hex encoding of a UTF-8 string (shared with the IPC writer). *)
fun journal_hex_string(text: string): string
