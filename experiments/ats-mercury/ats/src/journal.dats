#define ATS_DYNLOADFLAG 0
#include "share/atspre_staload.hats"
staload SBF = "libats/SATS/stringbuf.sats"
staload _ = "libats/DATS/stringbuf.dats"
staload SHA = "./sha256.sats"
staload F = "./frame.sats"
staload JSON = "./json.sats"
staload "./journal.sats"

%{#
#include <stdio.h>
#include <unistd.h>
#include <fcntl.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <time.h>
#include <errno.h>
%}

extern fun c_fwrite(buf: string, size: int, count: int, out: FILEref): int = "mac#fwrite"
extern fun c_fflush(out: FILEref): int = "mac#fflush"
extern fun c_fileno(out: FILEref): int = "mac#fileno"
extern fun c_fsync(fd: int): int = "mac#fsync"
extern fun c_fcntl3(fd: int, cmd: int, arg: int): int = "mac#fcntl"
extern fun c_ftruncate(fd: int, len: int): int = "mac#ftruncate"
extern fun c_flock(fd: int, how: int): int = "mac#flock"
extern fun c_rename(old: string, new: string): int = "mac#rename"
extern fun c_unlink(path: string): int = "mac#unlink"
extern fun c_mkdir(path: string, mode: int): int = "mac#mkdir"
extern fun c_chmod(path: string, mode: int): int = "mac#chmod"
extern fun c_getpid(): int = "mac#getpid"
typedef TS = $extype_struct "struct timespec" of { tv_sec = lint, tv_nsec = lint }
extern fun c_clock_gettime(clk: int, ts: &TS): int = "mac#clock_gettime"

macdef F_FULLFSYNC = $extval(int, "F_FULLFSYNC")
macdef LOCK_EX_NB = $extval(int, "(LOCK_EX | LOCK_NB)")
macdef CLOCK_REALTIME = $extval(int, "CLOCK_REALTIME")

fn ulit(x: int): ulint = g0int2uint_int_ulint(x)
fn int_of_ulint(x: ulint): int = g0uint2int_uint_int(g0uint2uint_ulint_uint(x))
fn max_ulint(): ulint = g0uint_lnot_ulint(ulit(0))
fn uadd(a: ulint, b: ulint): ulint = g0uint_add_ulint(a, b)
fn usub(a: ulint, b: ulint): ulint = g0uint_sub_ulint(a, b)
fn umul(a: ulint, b: ulint): ulint = g0uint_mul_ulint(a, b)
fn udiv(a: ulint, b: ulint): ulint = g0uint_div_ulint(a, b)
fn ueq(a: ulint, b: ulint): bool = g0uint_eq_ulint(a, b)
fn ugt(a: ulint, b: ulint): bool = g0uint_gt_ulint(a, b)
fn uis0(a: ulint): bool = g0uint_iseqz_ulint(a)
fn izero(x: int): bool = g0int_eq_int(x, 0)
fn iadd(a: int, b: int): int = g0int_add_int(a, b)
fn isub(a: int, b: int): int = g0int_sub_int(a, b)
fn ieq(a: int, b: int): bool = g0int_eq_int(a, b)
fn ine(a: int, b: int): bool = g0int_neq_int(a, b)
fn ilt(a: int, b: int): bool = g0int_lt_int(a, b)
fn igt(a: int, b: int): bool = g0int_gt_int(a, b)
fn ile(a: int, b: int): bool = g0int_lte_int(a, b)

fn sz_of(x: int): size_t = g1ofg0_uint(g0int2uint_int_size(x))

fun sbf_take_string(sbf: $SBF.stringbuf): string = let
  val sp = $SBF.stringbuf_takeout_all(sbf)
  val () = $SBF.stringbuf_free(sbf)
  val s = strptr2string(sp)
in
  g0ofg1_string(s)
end

fn err_append(err: !$SBF.stringbuf, msg: string): void = let
  val _ = $SBF.stringbuf_insert_string(err, msg)
in
  ()
end

fn buf_len(buf: !$SBF.stringbuf): int = sz2i($SBF.stringbuf_get_size(buf))

fn byte_at(buf: !$SBF.stringbuf, i: int): int = let
  val v = $SBF.stringbuf_get_at(buf, sz_of(i))
in
  if v < 0 then ~1 else v
end

fn copy_sbuf(dst: !$SBF.stringbuf, src: !$SBF.stringbuf, start: int, len: int): void = let
  var i: int = 0
in
  while (i < len) {
    val b = byte_at(src, iadd(start, i))
    val c = checkast_charNZ(int2char0(if b < 0 then 32 else b), "copy")
    val _ = $SBF.stringbuf_insert_char(dst, c)
    val () = i := iadd(i, 1)
  }
end

fn write_all_file(out: FILEref, s: string, n: int): int = let
  val w = c_fwrite(s, 1, n, out)
in
  if ieq(w, n) then 0 else 1
end

fn durable_sync_fd(fd: int): int =
  if ieq(c_fcntl3(fd, F_FULLFSYNC, 0), 0) then 0 else c_fsync(fd)

fn report_error(msg: string): void = let
  val () = prerr_string(msg)
in
  prerr_string("\n")
end

fn path_join(a: string, b: string): string = let
  val sbf = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(sbf, a)
  val na = buf_len(sbf)
  val () =
    if na > 0 && byte_at(sbf, na - 1) = 47 then ()
    else let val _ = $SBF.stringbuf_insert_string(sbf, "/") in () end
  val _ = $SBF.stringbuf_insert_string(sbf, b)
in
  sbf_take_string(sbf)
end

fn path_dirname(path: string): string = let
  val ps = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(ps, path)
  val n = buf_len(ps)
  var i: int = n - 1
  var slash: int = ~1
in
  while (slash < 0 && i >= 0) {
    val () = if byte_at(ps, i) = 47 then slash := i else ()
    val () = i := isub(i, 1)
  };
  let
    val res =
      if slash < 0 then "."
      else if slash = 0 then "/"
      else $F.frame_ascii_slice_string(ps, 0, slash)
    val () = $SBF.stringbuf_free(ps)
  in
    res
  end
end

fn now_ms(): ulint = let
  var ts: TS = $extval(TS, "((struct timespec){0,0})")
  val rc = c_clock_gettime(CLOCK_REALTIME, ts)
in
  if ~(izero(rc)) then ulit(0)
  else let
    val sec = g0int2uint_lint_ulint(ts.tv_sec)
    val nsec = g0int2uint_lint_ulint(ts.tv_nsec)
  in
    uadd(umul(sec, ulit(1000)), udiv(nsec, ulit(1000000)))
  end
end

fn ensure_dir(path: string): int =
  if test_file_isdir(path) = 1 then 0
  else if test_file_exists(path) then 1
  else if izero(c_mkdir(path, 448)) then 0
  else if test_file_isdir(path) = 1 then 0
  else 1

fn mkdir_p(path: string): int = let
  val ps = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(ps, path)
  val n = buf_len(ps)
  var i: int = 1
  var rc: int = 0
  val () = while (izero(rc) && i <= n) {
    val is_end = ieq(i, n)
    val is_slash = ilt(i, n) && byte_at(ps, i) = 47
    val () =
      if (is_end || is_slash) && i > 0 then let
        val pre = $F.frame_ascii_slice_string(ps, 0, i)
        val r = ensure_dir(pre)
        val () = if izero(r) then () else rc := 1
      in () end else ()
    val () = i := iadd(i, 1)
  }
  val () = $SBF.stringbuf_free(ps)
in
  rc
end

fn acquire_lock(dir: string, err: !$SBF.stringbuf): Option_vt(FILEref) = let
  val lp = path_join(dir, "writer.lock")
  val opt = fileref_open_opt(lp, file_mode_aa)
in
  case opt of
  | ~Some_vt(f) => let
      val fd = c_fileno(f)
      val rc = c_flock(fd, LOCK_EX_NB)
    in
      if izero(rc) then Some_vt(f)
      else let
        val () = fileref_close(f)
        val () = err_append(err, "writer_locked: another process is using this thread")
      in
        None_vt()
      end
    end
  | ~None_vt() => let
      val () = err_append(err, "open writer lock failed")
    in
      None_vt()
    end
end

implement journal_hex_string(text) = $JSON.json_hex_string(text)

(* ---------- SKIPC1 encoded value helpers ---------- *)

typedef NumToken = @{ ok = bool, ts = int, tn = int, next = int }
typedef StrToken = @{ ok = bool, hs = int, hl = int, next = int }

fn parse_digits_until(enc: !$SBF.stringbuf, pos: int, limit: int): @{ ok = bool, n = int, next = int } = let
  var p: int = pos
  var n: int = 0
  var ok: bool = true
in
  while (ok && p < limit && byte_at(enc, p) >= 48 && byte_at(enc, p) <= 57) {
    val d = byte_at(enc, p) - 48
    val () = if igt(n, 100000000) then ok := false else ()
    val () = if ok then n := iadd(g0int_mul_int(n, 10), d) else ()
    val () = p := iadd(p, 1)
  };
  if ok && p < limit && byte_at(enc, p) = 58 then
    @{ ok = true, n = n, next = iadd(p, 1) }
  else
    @{ ok = false, n = 0, next = pos }
end

fn enc_num_token(enc: !$SBF.stringbuf, pos: int): NumToken = let
  val limit = buf_len(enc)
in
  if pos < 0 || pos >= limit || byte_at(enc, pos) != 100 then
    @{ ok = false, ts = 0, tn = 0, next = pos }
  else let
    val p = parse_digits_until(enc, iadd(pos, 1), limit)
  in
    if ~(p.ok) then @{ ok = false, ts = 0, tn = 0, next = pos }
    else let
      val ts = p.next
      val next = iadd(ts, p.n)
    in
      if next > limit then @{ ok = false, ts = 0, tn = 0, next = pos }
      else @{ ok = true, ts = ts, tn = p.n, next = next }
    end
  end
end

fn enc_str_token(enc: !$SBF.stringbuf, pos: int): StrToken = let
  val limit = buf_len(enc)
in
  if pos < 0 || pos >= limit || byte_at(enc, pos) != 115 then
    @{ ok = false, hs = 0, hl = 0, next = pos }
  else let
    val p = parse_digits_until(enc, iadd(pos, 1), limit)
  in
    if ~(p.ok) then @{ ok = false, hs = 0, hl = 0, next = pos }
    else let
      val hs = p.next
      val hl = g0int_mul_int(p.n, 2)
      val next = iadd(hs, hl)
    in
      if next > limit then @{ ok = false, hs = 0, hl = 0, next = pos }
      else @{ ok = true, hs = hs, hl = hl, next = next }
    end
  end
end

fn stack_top(xs: List0(int)): int =
  case xs of
  | list_nil () => ~1
  | list_cons(x, _) => x

fn stack_set_top(xs: List0(int), v: int): List0(int) =
  case xs of
  | list_nil () => list_nil ()
  | list_cons(_, rest) => list_cons(v, rest)

fn stack_after_value(xs: List0(int)): List0(int) =
  case xs of
  | list_nil () => list_nil ()
  | list_cons(0, rest) => list_cons(0, rest)
  | list_cons(2, rest) => list_cons(1, rest)
  | list_cons(_, rest) => list_cons(1, rest)

fn stack_pop(xs: List0(int)): List0(int) =
  case xs of
  | list_nil () => list_nil ()
  | list_cons(_, rest) => rest

fn enc_skip_value(enc: !$SBF.stringbuf, start: int): int = let
  val n = buf_len(enc)
  var p: int = start
  var stack: List0(int) = list_nil ()
  var want: bool = true
  var done: bool = false
  var ok: bool = true
in
  while (ok && ~(done)) {
    val () =
      if want then let
        val tag = byte_at(enc, p)
        val () =
          if p >= n then ok := false
          else if tag = 110 || tag = 102 || tag = 116 then let
            val () = p := iadd(p, 1)
          in
            if stack_top(stack) < 0 then done := true
            else let val () = stack := stack_after_value(stack) val () = want := false in () end
          end
          else if tag = 100 then let
            val t = enc_num_token(enc, p)
          in
            if ~(t.ok) then ok := false
            else let
              val () = p := t.next
              val () = if stack_top(stack) < 0 then done := true
                       else let val () = stack := stack_after_value(stack) val () = want := false in () end
            in () end
          end
          else if tag = 115 then let
            val t = enc_str_token(enc, p)
          in
            if ~(t.ok) then ok := false
            else let
              val () = p := t.next
              val () = if stack_top(stack) < 0 then done := true
                       else let val () = stack := stack_after_value(stack) val () = want := false in () end
            in () end
          end
          else if tag = 97 then let
            val () = p := iadd(p, 1)
            val () = stack := list_cons(0, stack)
            val () = want := false
          in () end
          else if tag = 111 then let
            val () = p := iadd(p, 1)
            val () = stack := list_cons(1, stack)
            val () = want := false
          in () end
          else ok := false
      in () end
      else let
        val top = stack_top(stack)
      in
        if top < 0 then done := true
        else if p >= n then ok := false
        else if byte_at(enc, p) = 101 then let
          val () = p := iadd(p, 1)
          val () = stack := stack_pop(stack)
          val () = if stack_top(stack) < 0 then done := true
                   else let val () = stack := stack_after_value(stack) val () = want := false in () end
        in () end
        else if top = 0 then want := true
        else if top = 1 then let
          val t = enc_str_token(enc, p)
        in
          if ~(t.ok) then ok := false
          else let
            val () = p := t.next
            val () = stack := stack_set_top(stack, 2)
            val () = want := true
          in () end
        end
        else if top = 2 then want := true
        else ok := false
      end
    val () = ()
  };
  if ok && done then p else ~1
end

fn slice_eq_string(enc: !$SBF.stringbuf, start: int, len: int, want: string): bool = let
  val wlen = sz2i(string0_length(want))
in
  if len != wlen then false
  else let
    val ws = $SBF.stringbuf_make_nil(16)
    val _ = $SBF.stringbuf_insert_string(ws, want)
    var i: int = 0
    var ok: bool = true
    val () = while (ok && i < len) {
      val () = if byte_at(enc, iadd(start, i)) != byte_at(ws, i) then ok := false else ()
      val () = i := iadd(i, 1)
    }
  in
    let val () = $SBF.stringbuf_free(ws) in ok end
  end
end

fn parse_u64_ascii(enc: !$SBF.stringbuf, start: int, len: int): @{ ok = bool, v = ulint } =
  if len <= 0 then @{ ok = false, v = ulit(0) }
  else let
    val maxv = max_ulint()
    val div10 = udiv(maxv, ulit(10))
    var i: int = 0
    var acc: ulint = ulit(0)
    var ok: bool = true
  in
    while (ok && i < len) {
      val b = byte_at(enc, iadd(start, i))
      val () =
        if b < 48 || b > 57 then ok := false
        else let
          val d = ulit(b - 48)
          val () =
            if ugt(acc, div10) then ok := false
            else if ueq(acc, div10) && ugt(d, ulit(5)) then ok := false
            else acc := uadd(umul(acc, ulit(10)), d)
        in () end
      val () = i := iadd(i, 1)
    };
    @{ ok = ok, v = acc }
  end

fn hex_val(b: int): int =
  if b >= 48 && b <= 57 then b - 48
  else if b >= 97 && b <= 102 then b - 87
  else if b >= 65 && b <= 70 then b - 55
  else ~1

fn decode_hex_slice(enc: !$SBF.stringbuf, start: int, len: int, out: !$SBF.stringbuf): int = let
  var i: int = 0
  var ok: bool = true
in
  if g0int_mod_int(len, 2) != 0 then 1
  else let
    val () = while (ok && i < len) {
      val hi = hex_val(byte_at(enc, iadd(start, i)))
      val lo = hex_val(byte_at(enc, iadd(start, iadd(i, 1))))
      val () =
        if hi < 0 || lo < 0 then ok := false
        else let
          val b = iadd(g0int_mul_int(hi, 16), lo)
          val c = checkast_charNZ(int2char0(b), "hex byte")
          val _ = $SBF.stringbuf_insert_char(out, c)
        in () end
      val () = i := iadd(i, 2)
    }
  in
    if ok then 0 else 1
  end
end

fn top_has_key(enc: !$SBF.stringbuf, keyhex: string): bool = let
  val n = buf_len(enc)
in
  if n <= 0 || byte_at(enc, 0) != 111 then false
  else let
    var p: int = 1
    var found: bool = false
    var ok: bool = true
  in
    while (ok && ~(found) && p < n && byte_at(enc, p) != 101) {
      val k = enc_str_token(enc, p)
      val () =
        if ~(k.ok) then ok := false
        else let
          val () = if slice_eq_string(enc, k.hs, k.hl, keyhex) then found := true else ()
          val next = enc_skip_value(enc, k.next)
          val () = if next < 0 then ok := false else p := next
        in () end
    };
    found
  end
end

fn extract_at(enc: !$SBF.stringbuf, out: !$SBF.stringbuf): int = let
  val n = buf_len(enc)
in
  if n <= 0 || byte_at(enc, 0) != 111 then 1
  else let
    var p: int = 1
    var ok: bool = true
    var seen_at: bool = false
  in
    while (ok && p < n && byte_at(enc, p) != 101) {
      val k = enc_str_token(enc, p)
      val () =
        if ~(k.ok) then ok := false
        else let
          val is_at = slice_eq_string(enc, k.hs, k.hl, "6174")
          val vpos = k.next
          val vtag = byte_at(enc, vpos)
          val () =
            if is_at then let
              val () = seen_at := true
              val () = $SBF.stringbuf_remove_all(out)
            in
              if vtag = 110 then let
                val _ = $SBF.stringbuf_insert_string(out, "-")
              in () end
              else if vtag = 100 then let
                val t = enc_num_token(enc, vpos)
              in
                if ~(t.ok) then ok := false
                else let
                  val pv = parse_u64_ascii(enc, t.ts, t.tn)
                in
                  if ~(pv.ok) then ok := false
                  else let
                    val raw = $F.frame_ascii_slice_string(enc, t.ts, t.tn)
                    val _ = $SBF.stringbuf_insert_string(out, raw)
                  in () end
                end
              end else ok := false
            end else ()
          val next = enc_skip_value(enc, vpos)
          val () = if next < 0 then ok := false else p := next
        in () end
    };
    if ok then let
      val () = if ~(seen_at) then let val _ = $SBF.stringbuf_insert_string(out, "-") in () end else ()
    in
      if ok then 0 else 1
    end else 1
  end
end

typedef BlobRefCheck = @{ is_ref = bool, sha = string, len = ulint }

fn detect_blob_ref(enc: !$SBF.stringbuf): BlobRefCheck = let
  val n = buf_len(enc)
  val fail = @{ is_ref = false, sha = "", len = ulit(0) }
in
  if n <= 0 || byte_at(enc, 0) != 111 then fail
  else let
    var p: int = 1
    var count_blob: int = 0
    var count_len: int = 0
    var total_keys: int = 0
    var ok: bool = true
    val sha_sbf = $SBF.stringbuf_make_nil(64)
    var blen: ulint = ulit(0)
    var got_sha: bool = false
    val () = while (ok && p < n && byte_at(enc, p) != 101) {
      val k = enc_str_token(enc, p)
      val () =
        if ~(k.ok) then ok := false
        else let
          val is_blob = slice_eq_string(enc, k.hs, k.hl, "626c6f62")
          val is_len = slice_eq_string(enc, k.hs, k.hl, "6c656e")
          val vpos = k.next
          val vtag = byte_at(enc, vpos)
          val () =
            if is_blob then let
              val () = count_blob := iadd(count_blob, 1)
            in
              if vtag != 115 then ok := false
              else let
                val t = enc_str_token(enc, vpos)
              in
                if ~(t.ok) then ok := false
                else let
                  val () = $SBF.stringbuf_remove_all(sha_sbf)
                  val rc = decode_hex_slice(enc, t.hs, t.hl, sha_sbf)
                in
                  if ~(izero(rc)) then ok := false else got_sha := true
                end
              end
            end else if is_len then let
              val () = count_len := iadd(count_len, 1)
            in
              if vtag != 100 then ok := false
              else let
                val t = enc_num_token(enc, vpos)
              in
                if ~(t.ok) then ok := false
                else let
                  val pv = parse_u64_ascii(enc, t.ts, t.tn)
                in
                  if ~(pv.ok) then ok := false else blen := pv.v
                end
              end
            end else ok := false
          val next = enc_skip_value(enc, vpos)
          val () = if next < 0 then ok := false else p := next
          val () = total_keys := iadd(total_keys, 1)
        in () end
    };
    val is_ref = ok && p < n && byte_at(enc, p) = 101 && count_blob = 1 &&
                 count_len = 1 && total_keys = 2 && got_sha
  in
    if is_ref then let
      val sha = sbf_take_string(sha_sbf)
    in
      @{ is_ref = true, sha = sha, len = blen }
    end else let
      val () = $SBF.stringbuf_free(sha_sbf)
    in
      fail
    end
  end
end

fn resolve_frame_payload
  (dir: string, raw: !$SBF.stringbuf, frame: $F.Frame,
   out_enc: !$SBF.stringbuf, err: !$SBF.stringbuf): int = let
  val enc0 = $SBF.stringbuf_make_nil(64)
  val jerr = $SBF.stringbuf_make_nil(64)
  val rc = $JSON.json_parse_bytes(raw, frame.pstart, frame.plen, enc0, jerr)
in
  if ~(izero(rc)) then let
    val msg = sbf_take_string(jerr)
    val () = err_append(err, "refused_corruption: record ")
    val () = err_append(err, $F.frame_ulint_to_string(frame.seq))
    val () = err_append(err, ": ")
    val () = err_append(err, msg)
    val () = $SBF.stringbuf_free(enc0)
  in
    1
  end else let
    val () = $SBF.stringbuf_free(jerr)
    val br = detect_blob_ref(enc0)
  in
    if br.is_ref then let
      val berr = $SBF.stringbuf_make_nil(64)
      val blob = $F.frame_verify_blob(dir, br.sha, br.len, berr)
      val ben = buf_len(berr)
    in
      if ben > 0 then let
        val msg = sbf_take_string(berr)
        val () = err_append(err, "refused_dangling_blob (seq=")
        val () = err_append(err, $F.frame_ulint_to_string(frame.seq))
        val () = err_append(err, "): ")
        val () = err_append(err, msg)
        val () = $SBF.stringbuf_free(blob)
        val () = $SBF.stringbuf_free(enc0)
      in
        1
      end else let
        val () = $SBF.stringbuf_free(berr)
        val blen = buf_len(blob)
        val jerr2 = $SBF.stringbuf_make_nil(64)
        val rc2 = $JSON.json_parse_bytes(blob, 0, blen, out_enc, jerr2)
        val () = $SBF.stringbuf_free(blob)
      in
        if ~(izero(rc2)) then let
          val msg = sbf_take_string(jerr2)
          val () = err_append(err, "refused_corruption: record ")
          val () = err_append(err, $F.frame_ulint_to_string(frame.seq))
          val () = err_append(err, ": ")
          val () = err_append(err, msg)
          val () = $SBF.stringbuf_free(enc0)
        in
          1
        end else let
          val () = $SBF.stringbuf_free(jerr2)
          val () = $SBF.stringbuf_free(enc0)
          val olen = buf_len(out_enc)
        in
          if olen <= 0 || byte_at(out_enc, 0) != 111 then let
            val () = err_append(err, "refused_corruption: record ")
            val () = err_append(err, $F.frame_ulint_to_string(frame.seq))
            val () = err_append(err, ": record is not an object")
          in
            1
          end else let
            val ats = $SBF.stringbuf_make_nil(32)
            val arc = extract_at(out_enc, ats)
            val () = $SBF.stringbuf_free(ats)
            val () = if ~(izero(arc)) then let
              val () = err_append(err, "refused_corruption: record ")
              val () = err_append(err, $F.frame_ulint_to_string(frame.seq))
              val () = err_append(err, ": invalid at field")
            in () end else ()
          in
            if izero(arc) then 0 else 1
          end
        end
      end
    end else let
      val () = copy_sbuf(out_enc, enc0, 0, buf_len(enc0))
      val () = $SBF.stringbuf_free(enc0)
      val olen = buf_len(out_enc)
    in
      if olen <= 0 || byte_at(out_enc, 0) != 111 then let
        val () = err_append(err, "refused_corruption: record ")
        val () = err_append(err, $F.frame_ulint_to_string(frame.seq))
        val () = err_append(err, ": record is not an object")
      in
        1
      end else let
        val ats = $SBF.stringbuf_make_nil(32)
        val arc = extract_at(out_enc, ats)
        val () = $SBF.stringbuf_free(ats)
        val () = if ~(izero(arc)) then let
          val () = err_append(err, "refused_corruption: record ")
          val () = err_append(err, $F.frame_ulint_to_string(frame.seq))
          val () = err_append(err, ": invalid at field")
        in () end else ()
      in
        if izero(arc) then 0 else 1
      end
    end
  end
end

fun validate_frames
  (dir: string, raw: !$SBF.stringbuf, frames: List0($F.Frame),
   err: !$SBF.stringbuf): int =
  case frames of
  | list_nil () => 0
  | list_cons(f, rest) => let
      val enc = $SBF.stringbuf_make_nil(64)
      val rc = resolve_frame_payload(dir, raw, f, enc, err)
      val () = $SBF.stringbuf_free(enc)
    in
      if izero(rc) then validate_frames(dir, raw, rest, err) else 1
    end

typedef LastFrame = @{ has = bool, seq = ulint, sha = string }

fun last_frame_of(frames: List0($F.Frame)): LastFrame =
  case frames of
  | list_nil () => @{ has = false, seq = ulit(0), sha = "" }
  | list_cons(f, rest) => let
      val lr = last_frame_of(rest)
    in
      if lr.has then lr else @{ has = true, seq = f.seq, sha = f.sha }
    end

(* ---------- Blob publication ---------- *)

fn publish_blob_ready
  (dir: string, payload_s: string, plen: int, sha: string,
   err: !$SBF.stringbuf): int = let
  val blobs = path_join(dir, "blobs")
  val final_path = path_join(blobs, sha)
in
  if test_file_exists(final_path) then let
    val tmp_err = $SBF.stringbuf_make_nil(64)
    val existing = $F.frame_read_file(final_path, tmp_err)
    val en = buf_len(tmp_err)
    val () = $SBF.stringbuf_free(tmp_err)
  in
    if en > 0 then let
      val () = err_append(err, "corrupted existing blob at ")
      val () = err_append(err, final_path)
      val () = $SBF.stringbuf_free(existing)
    in
      1
    end else let
      val actual_len = buf_len(existing)
      val digest = $SHA.sha256_hex_buf(existing, 0, actual_len)
      val () = $SBF.stringbuf_free(existing)
    in
      if digest != sha then let
        val () = err_append(err, "corrupted existing blob at ")
        val () = err_append(err, final_path)
      in
        1
      end else 0
    end
  end else let
    val pid = c_getpid()
    val sha_sbf = $SBF.stringbuf_make_nil(64)
    val _ = $SBF.stringbuf_insert_string(sha_sbf, sha)
    val sha16 = $F.frame_ascii_slice_string(sha_sbf, 0, 16)
    val () = $SBF.stringbuf_free(sha_sbf)
    val tmp_sbf = $SBF.stringbuf_make_nil(64)
    val _ = $SBF.stringbuf_insert_string(tmp_sbf, ".tmp.")
    val _ = $SBF.stringbuf_insert_int(tmp_sbf, pid)
    val _ = $SBF.stringbuf_insert_string(tmp_sbf, ".")
    val _ = $SBF.stringbuf_insert_string(tmp_sbf, sha16)
    val tmp_name = path_join(blobs, sbf_take_string(tmp_sbf))
    val opt = fileref_open_opt(tmp_name, file_mode_w)
  in
    case opt of
    | ~Some_vt(f) => let
        val _ = c_chmod(tmp_name, 384)
        val rc1 = write_all_file(f, payload_s, plen)
        val () = if izero(rc1) then let val _ = c_fflush(f) in () end else ()
        val fd = c_fileno(f)
        val sync_rc = if izero(rc1) then durable_sync_fd(fd) else rc1
        val () = fileref_close(f)
      in
        if ~(izero(sync_rc)) then let
          val _ = c_unlink(tmp_name)
          val () = err_append(err, "write blob failed")
        in
          1
        end else let
          val tmp_err = $SBF.stringbuf_make_nil(64)
          val check = $F.frame_read_file(tmp_name, tmp_err)
          val en = buf_len(tmp_err)
          val () = $SBF.stringbuf_free(tmp_err)
          val clen = buf_len(check)
          val digest: string = if en = 0 then $SHA.sha256_hex_buf(check, 0, clen) else ""
          val () = $SBF.stringbuf_free(check)
        in
          if en > 0 || clen != plen || neq_string_string(digest, sha) then let
            val _ = c_unlink(tmp_name)
            val () = err_append(err, "staged blob digest mismatch before rename")
          in
            1
          end else if ~(izero(c_rename(tmp_name, final_path))) then let
            val _ = c_unlink(tmp_name)
            val () = err_append(err, "rename blob failed")
          in
            1
          end else $F.frame_file_sync_dir(blobs, err)
        end
      end
    | ~None_vt() => let
        val () = err_append(err, "create blob failed")
      in
        1
      end
  end
end

fn publish_blob
  (dir: string, payload_s: string, plen: int, sha: string,
   err: !$SBF.stringbuf): int = let
  val blobs = path_join(dir, "blobs")
  var okdir: bool = test_file_isdir(blobs) = 1
  val () =
    if okdir then ()
    else if test_file_exists(blobs) then err_append(err, "blobs is not a directory")
    else if izero(c_mkdir(blobs, 448)) then okdir := true
    else if test_file_isdir(blobs) = 1 then okdir := true
    else err_append(err, "create blobs directory failed")
in
  if okdir then publish_blob_ready(dir, payload_s, plen, sha, err) else 1
end

(* ---------- Journal append ---------- *)

fn build_payload
  (recbuf: !$SBF.stringbuf, has_at: bool): $SBF.stringbuf = let
  val rlen = buf_len(recbuf)
  val out = $SBF.stringbuf_make_nil(64)
in
  if has_at then let
    val () = copy_sbuf(out, recbuf, 0, rlen)
  in
    out
  end else let
    var i: int = 0
    var brace: int = ~1
    val () = while (brace < 0 && i < rlen) {
      val () = if byte_at(recbuf, i) = 123 then brace := i else ()
      val () = i := iadd(i, 1)
    }
    var j: int = iadd(brace, 1)
    var empty: bool = true
    val () = while (j < rlen && (byte_at(recbuf, j) = 32 || byte_at(recbuf, j) = 9 ||
                                 byte_at(recbuf, j) = 10 || byte_at(recbuf, j) = 13)) {
      val () = j := iadd(j, 1)
    }
    val () = if j < rlen && byte_at(recbuf, j) = 125 then empty := true else empty := false
    val _ = $SBF.stringbuf_insert_string(out, "{\"at\":")
    val _ = $SBF.stringbuf_insert_string(out, $F.frame_ulint_to_string(now_ms()))
    val () = if empty then () else let val _ = $SBF.stringbuf_insert_string(out, ",") in () end
    var k: int = iadd(brace, 1)
    val () = while (k < rlen) {
      val b = byte_at(recbuf, k)
      val c = checkast_charNZ(int2char0(if b < 0 then 32 else b), "json")
      val _ = $SBF.stringbuf_insert_char(out, c)
      val () = k := iadd(k, 1)
    }
  in
    out
  end
end

fn inspect_journal
  (dir: string, err: !$SBF.stringbuf): @{ rc = int, seq = ulint, sha = string } = let
  val jpath = path_join(dir, "journal.hlog")
in
  if ~(test_file_exists(jpath)) then
    @{ rc = 0, seq = ulit(1), sha = $F.frame_genesis() }
  else let
    val tmp_err = $SBF.stringbuf_make_nil(64)
    val jraw = $F.frame_read_file(jpath, tmp_err)
    val en = buf_len(tmp_err)
  in
    if en > 0 then let
      val msg = sbf_take_string(tmp_err)
      val () = err_append(err, "read journal.hlog: ")
      val () = err_append(err, msg)
      val () = $SBF.stringbuf_free(jraw)
    in
      @{ rc = 1, seq = ulit(0), sha = "" }
    end else let
      val () = $SBF.stringbuf_free(tmp_err)
      val pr = $F.frame_parse("HJNL2", jraw)
      val kind = $F.frame_tail_kind(pr.tail)
      val detail = $F.frame_tail_detail(pr.tail)
    in
      if kind = "torn" then let
        val () = err_append(err, "the last record is incomplete: ")
        val () = err_append(err, detail)
        val () = $SBF.stringbuf_free(jraw)
      in
        @{ rc = 1, seq = ulit(0), sha = "" }
      end else if kind = "corrupt" then let
        val () = err_append(err, "refused_corruption: ")
        val () = err_append(err, detail)
        val () = $SBF.stringbuf_free(jraw)
      in
        @{ rc = 1, seq = ulit(0), sha = "" }
      end else let
        val vrc = validate_frames(dir, jraw, pr.frames, err)
        val lf = last_frame_of(pr.frames)
        val () = $SBF.stringbuf_free(jraw)
      in
        if izero(vrc) then
          (if lf.has then @{ rc = 0, seq = uadd(lf.seq, ulit(1)), sha = lf.sha }
           else @{ rc = 0, seq = ulit(1), sha = $F.frame_genesis() })
        else @{ rc = 1, seq = ulit(0), sha = "" }
      end
    end
  end
end

fn do_append(dir: string, record_path: string, err: !$SBF.stringbuf): int = let
  val recbuf = $F.frame_read_file(record_path, err)
  val ren = buf_len(err)
in
  if ren > 0 then let
    val () = $SBF.stringbuf_free(recbuf)
  in
    1
  end else let
    val enc = $SBF.stringbuf_make_nil(64)
    val jerr = $SBF.stringbuf_make_nil(64)
    val rlen = buf_len(recbuf)
    val rc = $JSON.json_parse_bytes(recbuf, 0, rlen, enc, jerr)
  in
    if ~(izero(rc)) then let
      val msg = sbf_take_string(jerr)
      val () = err_append(err, "invalid record JSON: ")
      val () = err_append(err, msg)
      val () = $SBF.stringbuf_free(enc)
      val () = $SBF.stringbuf_free(recbuf)
    in
      1
    end else let
      val () = $SBF.stringbuf_free(jerr)
      val elen = buf_len(enc)
      val is_obj = elen > 0 && byte_at(enc, 0) = 111
      val ats = $SBF.stringbuf_make_nil(32)
      val arc = if is_obj then extract_at(enc, ats) else 1
      val has_at = if is_obj then top_has_key(enc, "6174") else false
      val () = $SBF.stringbuf_free(ats)
      val () = $SBF.stringbuf_free(enc)
    in
      if ~(is_obj) then let
        val () = err_append(err, "record must be a JSON object")
        val () = $SBF.stringbuf_free(recbuf)
      in
        1
      end else if ~(izero(arc)) then let
        val () = err_append(err, "invalid record: at must be a non-negative integer")
        val () = $SBF.stringbuf_free(recbuf)
      in
        1
      end else let
        val payload = build_payload(recbuf, has_at)
        val () = $SBF.stringbuf_free(recbuf)
        val plen = buf_len(payload)
        val jpath = path_join(dir, "journal.hlog")
        val insp = inspect_journal(dir, err)
      in
        if ~(izero(insp.rc)) then let
          val () = $SBF.stringbuf_free(payload)
        in
          1
        end else if plen >= 32768 then let
          val sha = $SHA.sha256_hex_buf(payload, 0, plen)
          val payload_sp = $SBF.stringbuf_takeout_all(payload)
          val () = $SBF.stringbuf_free(payload)
          val payload_s = g0ofg1_string(strptr2string(payload_sp))
          val prc = publish_blob(dir, payload_s, plen, sha, err)
        in
          if ~(izero(prc)) then 1
          else let
            val refs = $SBF.stringbuf_make_nil(128)
            val _ = $SBF.stringbuf_insert_string(refs, "{\"blob\":\"")
            val _ = $SBF.stringbuf_insert_string(refs, sha)
            val _ = $SBF.stringbuf_insert_string(refs, "\",\"len\":")
            val _ = $SBF.stringbuf_insert_string(refs, $F.frame_ulint_to_string(ulit(plen)))
            val _ = $SBF.stringbuf_insert_string(refs, "}")
            val ferr = $SBF.stringbuf_make_nil(64)
            val fsha = $F.frame_append_file(jpath, "HJNL2", insp.seq, insp.sha, refs, ferr)
            val fen = buf_len(ferr)
          in
            if fen > 0 || fsha = "" then let
              val msg = if fen > 0 then sbf_take_string(ferr)
                        else let val () = $SBF.stringbuf_free(ferr) in "write record failed" end
              val () = err_append(err, msg)
            in
              1
            end else let
              val () = $SBF.stringbuf_free(ferr)
            in
              $F.frame_file_sync_dir(dir, err)
            end
          end
        end else let
          val ferr = $SBF.stringbuf_make_nil(64)
          val fsha = $F.frame_append_file(jpath, "HJNL2", insp.seq, insp.sha, payload, ferr)
          val fen = buf_len(ferr)
        in
          if fen > 0 || fsha = "" then let
            val msg = if fen > 0 then sbf_take_string(ferr)
                      else let val () = $SBF.stringbuf_free(ferr) in "write record failed" end
            val () = err_append(err, msg)
          in
            1
          end else let
            val () = $SBF.stringbuf_free(ferr)
          in
            $F.frame_file_sync_dir(dir, err)
          end
        end
      end
    end
  end
end

implement journal_append_file(dir, record_path) = let
  val err = $SBF.stringbuf_make_nil(64)
  val v1path = path_join(dir, "thread.hlog")
  val rc =
    if test_file_exists(v1path) then let
      val () = err_append(err, "this thread uses an old format that is read-only")
    in 1 end
    else if ~(izero(mkdir_p(dir))) then let
      val () = err_append(err, "create thread directory failed")
    in 1 end
    else let
      val opt = acquire_lock(dir, err)
    in
      case opt of
      | ~Some_vt(lf) => let
          val r = do_append(dir, record_path, err)
          val () = fileref_close(lf)
        in r end
      | ~None_vt() => 1
    end
  val en = buf_len(err)
in
  if ~(izero(rc)) then let
    val msg = if en > 0 then sbf_take_string(err)
              else (let val () = $SBF.stringbuf_free(err) in "journal append failed" end)
  in
    report_error(msg); rc
  end else let
    val () = $SBF.stringbuf_free(err)
  in 0 end
end

(* ---------- Recovery ---------- *)

fn do_recover(dir: string, err: !$SBF.stringbuf): int = let
  val jpath = path_join(dir, "journal.hlog")
in
  if ~(test_file_exists(jpath)) then let
    val () = err_append(err, "no journal.hlog in ")
    val () = err_append(err, dir)
  in
    1
  end else let
    val tmp_err = $SBF.stringbuf_make_nil(64)
    val jraw = $F.frame_read_file(jpath, tmp_err)
    val en = buf_len(tmp_err)
  in
    if en > 0 then let
      val msg = sbf_take_string(tmp_err)
      val () = err_append(err, "read journal.hlog: ")
      val () = err_append(err, msg)
      val () = $SBF.stringbuf_free(jraw)
    in
      1
    end else let
      val () = $SBF.stringbuf_free(tmp_err)
      val pr = $F.frame_parse("HJNL2", jraw)
      val kind = $F.frame_tail_kind(pr.tail)
      val detail = $F.frame_tail_detail(pr.tail)
    in
      if kind = "corrupt" then let
        val () = err_append(err, "refused_corruption: ")
        val () = err_append(err, detail)
        val () = $SBF.stringbuf_free(jraw)
      in
        1
      end else let
        val vrc = validate_frames(dir, jraw, pr.frames, err)
        val () = $SBF.stringbuf_free(jraw)
      in
        if ~(izero(vrc)) then 1
        else if kind = "torn" then let
          val rerr = $SBF.stringbuf_make_nil(64)
          val _ = $F.frame_repair_torn_tail(jpath, "HJNL2", rerr)
          val ren = buf_len(rerr)
        in
          if ren > 0 then let
            val msg = sbf_take_string(rerr)
            val () = err_append(err, msg)
          in
            1
          end else let
            val () = $SBF.stringbuf_free(rerr)
          in
            0
          end
        end else 0
      end
    end
  end
end

implement journal_recover_dir(dir) = let
  val err = $SBF.stringbuf_make_nil(64)
  val v1path = path_join(dir, "thread.hlog")
  val jpath = path_join(dir, "journal.hlog")
  val rc =
    if test_file_exists(v1path) then let
      val () = err_append(err, "this thread uses an old format that is read-only")
    in 1 end
    else if ~(test_file_exists(jpath)) then let
      val () = err_append(err, "no journal.hlog in ")
      val () = err_append(err, dir)
    in 1 end
    else let
      val opt = acquire_lock(dir, err)
    in
      case opt of
      | ~Some_vt(lf) => let
          val r = do_recover(dir, err)
          val () = fileref_close(lf)
        in r end
      | ~None_vt() => 1
    end
  val en = buf_len(err)
in
  if ~(izero(rc)) then let
    val msg = if en > 0 then sbf_take_string(err)
              else (let val () = $SBF.stringbuf_free(err) in "journal recover failed" end)
  in
    report_error(msg); rc
  end else let
    val () = $SBF.stringbuf_free(err)
  in 0 end
end

(* ---------- Journal streaming ---------- *)

fn write_string_file(out: FILEref, s: string): int = let
  val n = sz2i(string0_length(s))
  val w = c_fwrite(s, 1, n, out)
  val _ = c_fflush(out)
in
  if ieq(w, n) then 0 else 1
end

fn build_x_stream(detail: string): string = let
  val out = $SBF.stringbuf_make_nil(128)
  val _ = $SBF.stringbuf_insert_string(out, "SKIPC1\nX ")
  val _ = $SBF.stringbuf_insert_string(out, journal_hex_string(detail))
  val _ = $SBF.stringbuf_insert_string(out, "\n")
in
  sbf_take_string(out)
end

typedef StepInfo = @{
  has_frame = bool,
  frame = $F.Frame,
  next = int,
  tail = $F.FrameTail
}

fn step_to_info(step: $F.FrameStep): StepInfo =
  case step of
  | $F.FrameStep_frame(f, next) => @{
      has_frame = true, frame = f, next = next, tail = $F.FrameTail_clean
    }
  | $F.FrameStep_tail(t) => @{
      has_frame = false,
      frame = @{ seq = ulit(0), meta_count = 0,
                 m0 = "", m1 = "", m2 = "", m3 = "", m4 = "",
                 pstart = 0, plen = 0, sha = "" },
      next = 0, tail = t
    }

fn stream_emit_frame
  (dir: string, raw: !$SBF.stringbuf, f: $F.Frame,
   frames_out: !$SBF.stringbuf, err: !$SBF.stringbuf): int = let
  val enc = $SBF.stringbuf_make_nil(64)
  val ferr = $SBF.stringbuf_make_nil(64)
  val rrc = resolve_frame_payload(dir, raw, f, enc, ferr)
in
  if ~(izero(rrc)) then let
    val msg = sbf_take_string(ferr)
    val () = err_append(err, msg)
    val () = $SBF.stringbuf_free(enc)
  in
    1
  end else let
    val () = $SBF.stringbuf_free(ferr)
    val ats = $SBF.stringbuf_make_nil(32)
    val arc = extract_at(enc, ats)
  in
    if ~(izero(arc)) then let
      val () = err_append(err, "invalid at field in record")
      val () = $SBF.stringbuf_free(enc)
      val () = $SBF.stringbuf_free(ats)
    in
      1
    end else let
      val ats_str = sbf_take_string(ats)
      val _ = $SBF.stringbuf_insert_string(frames_out, "F ")
      val _ = $SBF.stringbuf_insert_string(frames_out, $F.frame_ulint_to_string(f.seq))
      val _ = $SBF.stringbuf_insert_string(frames_out, " ")
      val _ = $SBF.stringbuf_insert_string(frames_out, ats_str)
      val _ = $SBF.stringbuf_insert_string(frames_out, " ")
      val _ = $SBF.stringbuf_insert_string(frames_out, f.sha)
      val _ = $SBF.stringbuf_insert_string(frames_out, " ")
      val () = copy_sbuf(frames_out, enc, 0, buf_len(enc))
      val _ = $SBF.stringbuf_insert_string(frames_out, "\n")
      val () = $SBF.stringbuf_free(enc)
    in
      0
    end
  end
end

implement journal_stream_dir(dir, out) = let
  val jpath = path_join(dir, "journal.hlog")
  val err = $SBF.stringbuf_make_nil(64)
  val raw = $F.frame_read_file(jpath, err)
  val en = buf_len(err)
in
  if en > 0 then let
    val msg = sbf_take_string(err)
    val line = build_x_stream(msg)
    val _ = write_string_file(out, line)
    val () = $SBF.stringbuf_free(raw)
  in
    1
  end else let
    val () = $SBF.stringbuf_free(err)
    val n = buf_len(raw)
    val frames_out = $SBF.stringbuf_make_nil(256)
    val ferr = $SBF.stringbuf_make_nil(64)
    var at: int = 0
    var cur_seq: ulint = ulit(1)
    var cur_prev: string = $F.frame_genesis()
    var tail: $F.FrameTail = $F.FrameTail_clean
    var go: bool = true
    var failed: bool = false
    val () = while (go && at < n) {
      val info = step_to_info($F.frame_read_one("HJNL2", raw, at, cur_seq, cur_prev))
      val () =
        if info.has_frame then let
          val r = stream_emit_frame(dir, raw, info.frame, frames_out, ferr)
        in
          if izero(r) then let
            val () = at := info.next
            val () = cur_prev := info.frame.sha
            val () = cur_seq := uadd(cur_seq, ulit(1))
          in () end
          else let
            val () = failed := true
            val () = go := false
          in () end
        end else let
          val () = tail := info.tail
          val () = go := false
        in () end
    }
    val () = $SBF.stringbuf_free(raw)
    val fen = buf_len(ferr)
  in
    if failed || fen > 0 then let
      val msg = if fen > 0 then sbf_take_string(ferr)
                else let val () = $SBF.stringbuf_free(ferr) in "stream failed" end
      val line = build_x_stream(msg)
      val _ = write_string_file(out, line)
      val () = $SBF.stringbuf_free(frames_out)
    in
      1
    end else let
      val () = $SBF.stringbuf_free(ferr)
      val res = $SBF.stringbuf_make_nil(256)
      val _ = $SBF.stringbuf_insert_string(res, "SKIPC1\n")
      val () = copy_sbuf(res, frames_out, 0, buf_len(frames_out))
      val _ = $SBF.stringbuf_insert_string(res, "T ")
      val _ = $SBF.stringbuf_insert_string(res, $F.frame_tail_kind(tail))
      val _ = $SBF.stringbuf_insert_string(res, " ")
      val _ = $SBF.stringbuf_insert_string(res, $F.frame_ulint_to_string($F.frame_tail_offset(tail)))
      val _ = $SBF.stringbuf_insert_string(res, " ")
      val _ = $SBF.stringbuf_insert_string(res, journal_hex_string($F.frame_tail_detail(tail)))
      val _ = $SBF.stringbuf_insert_string(res, "\nZ\n")
      val s = sbf_take_string(res)
      val wrc = write_string_file(out, s)
      val () = $SBF.stringbuf_free(frames_out)
    in
      if izero(wrc) then 0 else 1
    end
  end
end

(* ---------- $F.Frame check ---------- *)

fn parse_u64_string(s: string): @{ ok = bool, v = ulint } = let
  val sbf = $SBF.stringbuf_make_nil(16)
  val _ = $SBF.stringbuf_insert_string(sbf, s)
  val n = buf_len(sbf)
  val r = parse_u64_ascii(sbf, 0, n)
  val () = $SBF.stringbuf_free(sbf)
in
  r
end

fun check_frames
  (dir: string, magic: string, frames: List0($F.Frame),
   outbuf: !$SBF.stringbuf, err: !$SBF.stringbuf): int =
  case frames of
  | list_nil () => 0
  | list_cons(f, rest) => let
      val _ = $SBF.stringbuf_insert_string(outbuf, "frame ")
      val _ = $SBF.stringbuf_insert_string(outbuf, $F.frame_ulint_to_string(f.seq))
      val _ = $SBF.stringbuf_insert_string(outbuf, " ")
      val _ = $SBF.stringbuf_insert_string(outbuf, f.sha)
      val _ = $SBF.stringbuf_insert_string(outbuf, " ")
      val _ = $SBF.stringbuf_insert_string(outbuf, $F.frame_ulint_to_string(ulit(f.plen)))
      val _ = $SBF.stringbuf_insert_string(outbuf, "\n")
    in
      if magic = "HLOG1" && f.m3 != "-" then let
        val plen = parse_u64_string(f.m4)
      in
        if ~(plen.ok) then let
          val _ = $SBF.stringbuf_insert_string(outbuf, "error bad blob length at seq ")
          val _ = $SBF.stringbuf_insert_string(outbuf, $F.frame_ulint_to_string(f.seq))
          val _ = $SBF.stringbuf_insert_string(outbuf, "\n")
        in
          1
        end else let
          val berr = $SBF.stringbuf_make_nil(64)
          val blob = $F.frame_verify_blob(dir, f.m3, plen.v, berr)
          val ben = buf_len(berr)
        in
          if ben > 0 then let
            val msg = sbf_take_string(berr)
            val _ = $SBF.stringbuf_insert_string(outbuf, "error refused_dangling_blob (seq=")
            val _ = $SBF.stringbuf_insert_string(outbuf, $F.frame_ulint_to_string(f.seq))
            val _ = $SBF.stringbuf_insert_string(outbuf, "): ")
            val _ = $SBF.stringbuf_insert_string(outbuf, msg)
            val _ = $SBF.stringbuf_insert_string(outbuf, "\n")
            val () = $SBF.stringbuf_free(blob)
          in
            1
          end else let
            val () = $SBF.stringbuf_free(berr)
            val () = $SBF.stringbuf_free(blob)
          in
            check_frames(dir, magic, rest, outbuf, err)
          end
        end
      end else check_frames(dir, magic, rest, outbuf, err)
    end

implement frame_check_file(path, layout, out) = let
  val magic: string = if layout = "v1" || layout = "HLOG1" then "HLOG1"
              else if layout = "v2" || layout = "HJNL2" || layout = "" then "HJNL2"
              else ""
  val err = $SBF.stringbuf_make_nil(64)
in
  if eq_string_string(magic, "") then let
    val () = $SBF.stringbuf_free(err)
    val line = "error unknown layout\n"
    val _ = write_string_file(out, line)
  in
    1
  end else let
    val raw = $F.frame_read_file(path, err)
    val en = buf_len(err)
  in
    if en > 0 then let
      val msg = sbf_take_string(err)
      val eb = $SBF.stringbuf_make_nil(128)
      val _ = $SBF.stringbuf_insert_string(eb, "error ")
      val _ = $SBF.stringbuf_insert_string(eb, msg)
      val _ = $SBF.stringbuf_insert_string(eb, "\n")
      val line = sbf_take_string(eb)
      val () = $SBF.stringbuf_free(raw)
      val _ = write_string_file(out, line)
    in
      1
    end else let
      val () = $SBF.stringbuf_free(err)
      val pr = $F.frame_parse(magic, raw)
      val outbuf = $SBF.stringbuf_make_nil(256)
      val _ = $SBF.stringbuf_insert_string(outbuf, "layout ")
      val _ = $SBF.stringbuf_insert_string(outbuf, magic)
      val _ = $SBF.stringbuf_insert_string(outbuf, "\n")
      val dir = path_dirname(path)
      val cerr = $SBF.stringbuf_make_nil(64)
      val frc = check_frames(dir, magic, pr.frames, outbuf, cerr)
      val () = $SBF.stringbuf_free(cerr)
      val () = if izero(frc) then let
        val _ = $SBF.stringbuf_insert_string(outbuf, "tail ")
        val _ = $SBF.stringbuf_insert_string(outbuf, $F.frame_tail_kind(pr.tail))
        val _ = $SBF.stringbuf_insert_string(outbuf, " ")
        val _ = $SBF.stringbuf_insert_string(outbuf, $F.frame_ulint_to_string($F.frame_tail_offset(pr.tail)))
        val _ = $SBF.stringbuf_insert_string(outbuf, " ")
        val _ = $SBF.stringbuf_insert_string(outbuf, $F.frame_tail_detail(pr.tail))
        val _ = $SBF.stringbuf_insert_string(outbuf, "\n")
      in () end else ()
      val s = sbf_take_string(outbuf)
      val wrc = write_string_file(out, s)
      val () = $SBF.stringbuf_free(raw)
    in
      if izero(frc) && izero(wrc) then 0 else 1
    end
  end
end
