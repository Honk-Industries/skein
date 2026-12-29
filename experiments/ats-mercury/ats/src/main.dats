#include "share/atspre_staload.hats"

staload SBF = "libats/SATS/stringbuf.sats"
staload _ = "libats/DATS/stringbuf.dats"
staload SHA = "ats/src/sha256.sats"
staload F = "ats/src/frame.sats"
staload J = "ats/src/journal.sats"
staload JSON = "ats/src/json.sats"
staload TEXT = "ats/src/text.sats"
staload PROC = "ats/src/proc.sats"

%{#
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include "libats/libc/CATS/string.cats"
%}

extern fun c_fwrite(buf: string, size: int, count: int, out: FILEref): int = "mac#fwrite"
extern fun c_fflush(out: FILEref): int = "mac#fflush"
extern fun c_exit(code: int): void = "mac#exit"
extern fun c_atoi(s: string): int = "mac#atoi"

fn sz_of(x: int): size_t = g1ofg0_uint(g0int2uint_int_size(x))
fn buf_len(buf: !$SBF.stringbuf): int = sz2i($SBF.stringbuf_get_size(buf))

fn sbf_take_string(sbf: $SBF.stringbuf): string = let
  val sp = $SBF.stringbuf_takeout_all(sbf)
  val () = $SBF.stringbuf_free(sbf)
  val s = strptr2string(sp)
in
  g0ofg1_string(s)
end

fn int_to_string(n: int): string = let
  val sbf = $SBF.stringbuf_make_nil(32)
  val _ = $SBF.stringbuf_insert_int(sbf, n)
in
  sbf_take_string(sbf)
end

fn str_cat(a: string, b: string): string = let
  val sbf = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(sbf, a)
  val _ = $SBF.stringbuf_insert_string(sbf, b)
in
  sbf_take_string(sbf)
end

fn write_string_file(out: FILEref, s: string): int = let
  val n = sz2i(string0_length(s))
  val w = c_fwrite(s, 1, n, out)
  val _ = c_fflush(out)
in
  if w = n then 0 else 1
end

fn read_file_string(path: string): string = let
  val opt = fileref_open_opt(path, file_mode_r)
in
  case opt of
  | ~Some_vt(f) => let
      val sp = fileref_get_file_string(f)
      val s = strptr2string(sp)
      val () = fileref_close(f)
    in
      g0ofg1_string(s)
    end
  | ~None_vt() => ""
end

fn read_stdin_string(): string = let
  val sp = fileref_get_file_string(stdin_ref)
  val s = strptr2string(sp)
in
  g0ofg1_string(s)
end

fun arg_at
  {n:int}{i:nat}
  (argc: int(n), argv: !argv(n), i: int(i), default: string): string =
  if i < argc then argv[i] else default

fun join_args_loop
  {n:int}{i:nat}
  (argc: int(n), argv: !argv(n), start: int, i: int(i),
   sbf: !$SBF.stringbuf): void =
  if i < argc then let
    val () = if i > start then let
      val _ = $SBF.stringbuf_insert_char(sbf, ' ')
    in () end else ()
    val _ = $SBF.stringbuf_insert_string(sbf, arg_at(argc, argv, i, ""))
  in
    join_args_loop(argc, argv, start, i + 1, sbf)
  end else ()

fun join_args{n:int}(argc: int(n), argv: !argv(n), start: int): string = let
  val sbf = $SBF.stringbuf_make_nil(128)
  val () = join_args_loop(argc, argv, start, 0, sbf)
in
  sbf_take_string(sbf)
end

fn usage(): int = let
  val () = println!("usage: skein-ats <command> [args...]")
  val () = println!("  json-check [file|-]")
  val () = println!("  journal-stream <thread-dir> <ipc-file|->")
  val () = println!("  journal-append <thread-dir> <record-json-file>")
  val () = println!("  journal-recover <thread-dir>")
  val () = println!("  frame-check <file> [v1|v2]")
  val () = println!("  text-render <op> [width] [text]")
  val () = println!("  run-command [--timeout-ms N] [--cancel-file PATH] -- PROGRAM [ARGS...]")
  val () = println!("  sha256 <file>")
in
  0
end

fun finish_json_parse
  (inp: FILEref, close: bool, out: $SBF.stringbuf, err: $SBF.stringbuf): int = let
  val rc = $JSON.json_parse_fileref(inp, out, err)
  val () = if close then fileref_close(inp) else ()
  val en = buf_len(err)
in
  if rc = 0 then let
    val tree = sbf_take_string(out)
    val () = $SBF.stringbuf_free(err)
    val _ = write_string_file(stdout_ref, tree)
    val _ = write_string_file(stdout_ref, "\n")
  in 0 end
  else let
    val msg = if en > 0 then sbf_take_string(err)
              else (let val () = $SBF.stringbuf_free(err) in "json parse failed" end)
    val () = $SBF.stringbuf_free(out)
    val () = prerrln!(str_cat("skein-ats: ", msg))
  in 1 end
end

fun cmd_json_check{n:int}(argc: int(n), argv: !argv(n)): int = let
  val path = arg_at(argc, argv, 2, "-")
  val out = $SBF.stringbuf_make_nil(128)
  val err = $SBF.stringbuf_make_nil(64)
in
  if path = "-" then finish_json_parse(stdin_ref, false, out, err)
  else case fileref_open_opt(path, file_mode_r) of
  | ~Some_vt(inp) => finish_json_parse(inp, true, out, err)
  | ~None_vt() => let
      val () = $SBF.stringbuf_free(out)
      val () = $SBF.stringbuf_free(err)
      val () = prerrln!(str_cat("skein-ats: cannot open ", path))
    in 1 end
end

fun stream_to(dir: string, out: FILEref, close: bool): int = let
  val rc = $J.journal_stream_dir(dir, out)
  val () = if close then fileref_close(out) else ()
in
  rc
end

fun cmd_journal_stream{n:int}(argc: int(n), argv: !argv(n)): int = let
  val dir = arg_at(argc, argv, 2, "")
  val target = arg_at(argc, argv, 3, "")
in
  if dir = "" || target = "" then let
    val () = prerrln!("skein-ats: journal-stream needs a directory and output path")
  in 2 end
  else if target = "-" then stream_to(dir, stdout_ref, false)
  else case fileref_open_opt(target, file_mode_w) of
  | ~Some_vt(out) => stream_to(dir, out, true)
  | ~None_vt() => let
      val () = prerrln!(str_cat("skein-ats: cannot open ", target))
    in 1 end
end

fun cmd_frame_check{n:int}(argc: int(n), argv: !argv(n)): int = let
  val path = arg_at(argc, argv, 2, "")
  val layout = arg_at(argc, argv, 3, "v2")
in
  if path = "" then let
    val () = prerrln!("skein-ats: frame-check needs a file")
  in 2 end
  else $J.frame_check_file(path, layout, stdout_ref)
end


fun cmd_text_render{n:int}(argc: int(n), argv: !argv(n)): int = let
  val operation = arg_at(argc, argv, 2, "")
  val text3 = if 3 < argc then arg_at(argc, argv, 3, "") else read_stdin_string()
in
  if operation = "" then let
    val () = prerrln!("skein-ats: text-render needs an operation")
  in 2 end
  else if operation = "sanitize" then write_string_file(stdout_ref, $TEXT.text_sanitize(text3))
  else if operation = "single-line" then write_string_file(stdout_ref, $TEXT.text_single_line(text3))
  else if operation = "strip-ansi" then write_string_file(stdout_ref, $TEXT.text_strip_ansi(text3))
  else if operation = "width" then write_string_file(stdout_ref, int_to_string($TEXT.text_display_width(text3)))
  else if operation = "pad-right" then let
    val w = c_atoi(arg_at(argc, argv, 3, "0"))
    val s = if 4 < argc then arg_at(argc, argv, 4, "") else read_stdin_string()
  in write_string_file(stdout_ref, $TEXT.text_pad_right(s, w)) end
  else if operation = "pad-left" then let
    val w = c_atoi(arg_at(argc, argv, 3, "0"))
    val s = if 4 < argc then arg_at(argc, argv, 4, "") else read_stdin_string()
  in write_string_file(stdout_ref, $TEXT.text_pad_left(s, w)) end
  else if operation = "truncate" then let
    val w = c_atoi(arg_at(argc, argv, 3, "0"))
    val s = if 4 < argc then arg_at(argc, argv, 4, "") else read_stdin_string()
  in write_string_file(stdout_ref, $TEXT.text_truncate_width(s, w)) end
  else if operation = "wrap" then let
    val w = c_atoi(arg_at(argc, argv, 3, "0"))
    val s = if 4 < argc then arg_at(argc, argv, 4, "") else read_stdin_string()
  in write_string_file(stdout_ref, $TEXT.text_wrap(s, w)) end
  else let
    val () = prerrln!(str_cat("skein-ats: unknown text-render operation: ", operation))
  in 1 end
end

typedef run_opts = @{ timeout = int, cancel = string, start = int }

fun parse_run_opts
  {n:int}{i:nat}
  (argc: int(n), argv: !argv(n), i: int(i),
   timeout_ms: int, cancel_file: string, parsing: bool): run_opts =
  if i < argc then let
    val a = arg_at(argc, argv, i, "")
  in
    if parsing && a = "--timeout-ms" && i + 1 < argc then
      parse_run_opts(argc, argv, i + 2, c_atoi(arg_at(argc, argv, i + 1, "0")), cancel_file, true)
    else if parsing && a = "--cancel-file" && i + 1 < argc then
      parse_run_opts(argc, argv, i + 2, timeout_ms, arg_at(argc, argv, i + 1, ""), true)
    else if parsing && a = "--" then
      @{ timeout = timeout_ms, cancel = cancel_file, start = i + 1 }
    else
      @{ timeout = timeout_ms, cancel = cancel_file, start = i }
  end else @{ timeout = timeout_ms, cancel = cancel_file, start = argc }

fun cmd_run_command{n:int}(argc: int(n), argv: !argv(n)): int =
  if 2 < argc then let
    val opts = parse_run_opts(argc, argv, 2, 0, "", true)
  in
    if opts.start < argc then let
      val command = join_args(argc, argv, opts.start)
      val result = $PROC.proc_run_command(command, opts.timeout, opts.cancel)
      val _ = write_string_file(stdout_ref, result)
      val _ = write_string_file(stdout_ref, "\n")
    in 0 end else let
      val () = prerrln!("skein-ats: run-command needs a command")
    in 1 end
  end else let
    val () = prerrln!("skein-ats: run-command needs a command")
  in 1 end

fun cmd_sha256{n:int}(argc: int(n), argv: !argv(n)): int = let
  val path = arg_at(argc, argv, 2, "")
  val err = $SBF.stringbuf_make_nil(64)
  val buf = $F.frame_read_file(path, err)
  val en = buf_len(err)
in
  if path = "" then let
    val () = $SBF.stringbuf_free(err)
    val () = $SBF.stringbuf_free(buf)
    val () = prerrln!("skein-ats: sha256 needs a file")
  in 2 end
  else if en > 0 then let
    val msg = sbf_take_string(err)
    val () = $SBF.stringbuf_free(buf)
    val () = prerrln!(str_cat("skein-ats: ", msg))
  in 1 end
  else let
    val n = buf_len(buf)
    val hex = $SHA.sha256_hex_buf(buf, 0, n)
    val () = $SBF.stringbuf_free(err)
    val () = $SBF.stringbuf_free(buf)
    val _ = write_string_file(stdout_ref, hex)
    val _ = write_string_file(stdout_ref, "\n")
  in 0 end
end

fun cmd_journal_append{n:int}(argc: int(n), argv: !argv(n)): int = let
  val dir = arg_at(argc, argv, 2, "")
  val record = arg_at(argc, argv, 3, "")
in
  if dir = "" || record = "" then let
    val () = prerrln!("skein-ats: journal-append needs a directory and record file")
  in 2 end
  else $J.journal_append_file(dir, record)
end

fun dispatch{n:int}(argc: int(n), argv: !argv(n)): int = let
  val cmd = arg_at(argc, argv, 1, "")
in
  if cmd = "" then usage()
  else if cmd = "-h" || cmd = "--help" then usage()
  else if cmd = "json-check" then cmd_json_check(argc, argv)
  else if cmd = "journal-stream" then cmd_journal_stream(argc, argv)
  else if cmd = "journal-append" then cmd_journal_append(argc, argv)
  else if cmd = "journal-recover" then let
    val dir = arg_at(argc, argv, 2, "")
  in
    if dir = "" then let
      val () = prerrln!("skein-ats: journal-recover needs a directory")
    in 2 end else $J.journal_recover_dir(dir)
  end
  else if cmd = "frame-check" then cmd_frame_check(argc, argv)
  else if cmd = "text-render" then cmd_text_render(argc, argv)
  else if cmd = "run-command" then cmd_run_command(argc, argv)
  else if cmd = "sha256" then cmd_sha256(argc, argv)
  else let
    val () = prerrln!(str_cat("skein-ats: unknown command: ", cmd))
  in 2 end
end

implement main0(argc, argv) = let
  val rc = dispatch(argc, argv)
in
  if rc = 0 then () else c_exit(rc)
end
