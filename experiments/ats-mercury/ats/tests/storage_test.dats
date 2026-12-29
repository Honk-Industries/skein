#include "share/atspre_staload.hats"
staload SBF = "libats/SATS/stringbuf.sats"
staload _ = "libats/DATS/stringbuf.dats"
staload SHA = "ats/src/sha256.sats"
staload F = "ats/src/frame.sats"
staload J = "ats/src/journal.sats"

%{#
#include <stdio.h>
#include <unistd.h>
#include <fcntl.h>
#include <sys/file.h>
%}

extern fun c_fwrite(buf: string, size: int, count: int, out: FILEref): int = "mac#fwrite"
extern fun c_fflush(out: FILEref): int = "mac#fflush"
extern fun c_fileno(out: FILEref): int = "mac#fileno"
extern fun c_flock(fd: int, how: int): int = "mac#flock"
extern fun c_unlink(path: string): int = "mac#unlink"
extern fun c_getpid(): int = "mac#getpid"
extern fun c_system(cmd: string): int = "mac#system"
extern fun c_mkdir(path: string, mode: int): int = "mac#mkdir"
extern fun c_exit(code: int): void = "mac#exit"

macdef LOCK_EX_NB = $extval(int, "(LOCK_EX | LOCK_NB)")

fn ulit(x: int): ulint = g0int2uint_int_ulint(x)
fn int_of_ulint(x: ulint): int = g0uint2int_uint_int(g0uint2uint_ulint_uint(x))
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

fn path_concat(a: string, b: string): string =
  str_cat(str_cat(a, "/"), b)

fn sbf_slice_string(buf: !$SBF.stringbuf, start: int, len: int): string =
  $F.frame_ascii_slice_string(buf, start, len)

fn sbf_to_string_copy(buf: !$SBF.stringbuf): string =
  $F.frame_ascii_slice_string(buf, 0, buf_len(buf))

fn sbf_put_byte(buf: !$SBF.stringbuf, b: int): void = let
  val c = checkast_charNZ(int2char0(b), "test byte")
  val _ = $SBF.stringbuf_insert_char(buf, c)
in
  ()
end

fn copy_range(src: !$SBF.stringbuf, start: int, len: int): $SBF.stringbuf = let
  val out = $SBF.stringbuf_make_nil(64)
  var i: int = 0
  val () = while (i < len) {
    val b = $SBF.stringbuf_get_at(src, sz_of(start + i))
    val () = sbf_put_byte(out, b)
    val () = i := i + 1
  }
in
  out
end

fn make_prefix(src: !$SBF.stringbuf, k: int): $SBF.stringbuf =
  copy_range(src, 0, k)

fn write_text_file(path: string, text: string): int = let
  val opt = fileref_open_opt(path, file_mode_w)
in
  case opt of
  | ~Some_vt(f) => let
      val n = sz2i(string0_length(text))
      val w = c_fwrite(text, 1, n, f)
      val _ = c_fflush(f)
      val () = fileref_close(f)
    in
      if g0int_eq_int(w, n) then 0 else 1
    end
  | ~None_vt() => 1
end

fn append_text_file(path: string, text: string): int = let
  val opt = fileref_open_opt(path, file_mode_a)
in
  case opt of
  | ~Some_vt(f) => let
      val n = sz2i(string0_length(text))
      val w = c_fwrite(text, 1, n, f)
      val _ = c_fflush(f)
      val () = fileref_close(f)
    in
      if g0int_eq_int(w, n) then 0 else 1
    end
  | ~None_vt() => 1
end

fn read_file_string(path: string): string = let
  val err = $SBF.stringbuf_make_nil(64)
  val raw = $F.frame_read_file(path, err)
  val s = sbf_to_string_copy(raw)
  val () = $SBF.stringbuf_free(raw)
  val () = $SBF.stringbuf_free(err)
in
  s
end

fn file_size(path: string): int = let
  val err = $SBF.stringbuf_make_nil(64)
  val raw = $F.frame_read_file(path, err)
  val n = buf_len(raw)
  val () = $SBF.stringbuf_free(raw)
  val () = $SBF.stringbuf_free(err)
in
  n
end

fn str_eq(a: string, b: string): bool = eq_string_string(a, b)

fn str_contains(hay: string, needle: string): bool = let
  val hs = $SBF.stringbuf_make_nil(64)
  val ns = $SBF.stringbuf_make_nil(16)
  val _ = $SBF.stringbuf_insert_string(hs, hay)
  val _ = $SBF.stringbuf_insert_string(ns, needle)
  val hn = buf_len(hs)
  val nn = buf_len(ns)
  var i: int = 0
  var found: bool = false
  val () = while (~(found) && i + nn <= hn) {
    var j: int = 0
    var ok: bool = true
    val () = while (ok && j < nn) {
      val a = $SBF.stringbuf_get_at(hs, sz_of(i + j))
      val b = $SBF.stringbuf_get_at(ns, sz_of(j))
      val () = if a != b then ok := false else ()
      val () = j := j + 1
    }
    val () = if ok then found := true else ()
    val () = i := i + 1
  }
  val () = $SBF.stringbuf_free(hs)
  val () = $SBF.stringbuf_free(ns)
in
  found
end

fn str_starts(hay: string, pre: string): bool = let
  val hs = $SBF.stringbuf_make_nil(64)
  val ps = $SBF.stringbuf_make_nil(16)
  val _ = $SBF.stringbuf_insert_string(hs, hay)
  val _ = $SBF.stringbuf_insert_string(ps, pre)
  val hn = buf_len(hs)
  val pn = buf_len(ps)
in
  if pn > hn then let
    val () = $SBF.stringbuf_free(hs)
    val () = $SBF.stringbuf_free(ps)
  in
    false
  end else let
    var i: int = 0
    var ok: bool = true
    val () = while (ok && i < pn) {
      val a = $SBF.stringbuf_get_at(hs, sz_of(i))
      val b = $SBF.stringbuf_get_at(ps, sz_of(i))
      val () = if a != b then ok := false else ()
      val () = i := i + 1
    }
    val () = $SBF.stringbuf_free(hs)
    val () = $SBF.stringbuf_free(ps)
  in
    ok
  end
end

fn check
  (name: string, cond: bool, pass: ref(int), fail: ref(int)): void =
  if cond then
    ref_set_elt(pass, ref_get_elt(pass) + 1)
  else let
    val () = ref_set_elt(fail, ref_get_elt(fail) + 1)
  in
    println!("FAIL: ", name)
  end

fun list_len_frames(xs: List0($F.Frame)): int =
  case xs of
  | list_nil () => 0
  | list_cons(_, rest) => 1 + list_len_frames(rest)

fun frame_nth(xs: List0($F.Frame), n: int): $F.Frame =
  case xs of
  | list_nil () => @{ seq = ulit(0), meta_count = 0,
                      m0 = "", m1 = "", m2 = "", m3 = "", m4 = "",
                      pstart = 0, plen = 0, sha = "" }
  | list_cons(f, rest) => if n = 0 then f else frame_nth(rest, n - 1)

fun contains_int(xs: List0(int), v: int): bool =
  case xs of
  | list_nil () => false
  | list_cons(x, rest) => if x = v then true else contains_int(rest, v)

fn parse_uint_string(s: string): int = let
  val sb = $SBF.stringbuf_make_nil(16)
  val _ = $SBF.stringbuf_insert_string(sb, s)
  val n = buf_len(sb)
  var i: int = 0
  var acc: int = 0
  var ok: bool = true
  val () = while (ok && i < n) {
    val b = $SBF.stringbuf_get_at(sb, sz_of(i))
    val () =
      if b < 48 || b > 57 then ok := false
      else acc := acc * 10 + (b - 48)
    val () = i := i + 1
  }
  val () = $SBF.stringbuf_free(sb)
in
  if ok then acc else ~1
end

fn build_frame_raw
  (magic: string, seqstr: string, lenstr: string, prev: string,
   shastr: string, payload: string, trailer_sha: string,
   trailer_nl: bool): $SBF.stringbuf = let
  val out = $SBF.stringbuf_make_nil(256)
  val _ = $SBF.stringbuf_insert_string(out, magic)
  val _ = $SBF.stringbuf_insert_string(out, " ")
  val _ = $SBF.stringbuf_insert_string(out, seqstr)
  val _ = $SBF.stringbuf_insert_string(out, " ")
  val _ = $SBF.stringbuf_insert_string(out, lenstr)
  val _ = $SBF.stringbuf_insert_string(out, " ")
  val _ = $SBF.stringbuf_insert_string(out, prev)
  val _ = $SBF.stringbuf_insert_string(out, " ")
  val _ = $SBF.stringbuf_insert_string(out, shastr)
  val _ = $SBF.stringbuf_insert_string(out, "\n")
  val _ = $SBF.stringbuf_insert_string(out, payload)
  val _ = $SBF.stringbuf_insert_string(out, "\nEND ")
  val _ = $SBF.stringbuf_insert_string(out, trailer_sha)
  val () = if trailer_nl then let val _ = $SBF.stringbuf_insert_string(out, "\n") in () end else ()
in
  out
end

fn frame_digest_for(seq: int, prev: string, payload: string): string = let
  val ps = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(ps, payload)
  val n = buf_len(ps)
  val d = $F.frame_digest("HJNL2", ulit(seq), 0, "", "", "", "", "", prev, ps, 0, n)
  val () = $SBF.stringbuf_free(ps)
in
  d
end

fn expect_tail
  (name: string, layout: string, raw: !$SBF.stringbuf,
   want_kind: string, want_detail: string,
   pass: ref(int), fail: ref(int)): void = let
  val pr = $F.frame_parse(layout, raw)
  val kind = $F.frame_tail_kind(pr.tail)
  val detail = $F.frame_tail_detail(pr.tail)
in
  check(name, str_eq(kind, want_kind) && str_eq(detail, want_detail), pass, fail)
end

fn test_sha(pass: ref(int), fail: ref(int)): void = let
  val e = $SHA.sha256_hex_string("")
  val a = $SHA.sha256_hex_string("abc")
  val l = $SHA.sha256_hex_string("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")
  val sbf = $SBF.stringbuf_make_nil(16)
  val _ = $SBF.stringbuf_insert_string(sbf, "abc")
  val b = $SHA.sha256_hex_buf(sbf, 0, 3)
  val () = $SBF.stringbuf_free(sbf)
in
  check("sha empty",
    str_eq(e, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"), pass, fail);
  check("sha abc",
    str_eq(a, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"), pass, fail);
  check("sha 56 bytes",
    str_eq(l, "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"), pass, fail);
  check("sha buf abc",
    str_eq(b, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"), pass, fail)
end

fn test_v1(pass: ref(int), fail: ref(int)): void = let
  val path = if test_file_exists("../../tests/fixtures/v1/thread/thread.hlog")
             then "../../tests/fixtures/v1/thread/thread.hlog"
             else "tests/fixtures/v1/thread/thread.hlog"
  val dir = if test_file_exists("../../tests/fixtures/v1/thread/thread.hlog")
            then "../../tests/fixtures/v1/thread"
            else "tests/fixtures/v1/thread"
  val err = $SBF.stringbuf_make_nil(64)
  val raw = $F.frame_read_file(path, err)
  val en = buf_len(err)
  val () = check("v1 fixture readable", en = 0, pass, fail)
in
  if en = 0 then let
    val pr = $F.frame_parse("HLOG1", raw)
    val kind = $F.frame_tail_kind(pr.tail)
    val n = list_len_frames(pr.frames)
    val f1 = frame_nth(pr.frames, 0)
    val f12 = frame_nth(pr.frames, 11)
    val f9 = frame_nth(pr.frames, 8)
    val f11 = frame_nth(pr.frames, 10)
    val berr1 = $SBF.stringbuf_make_nil(64)
    val b1 = $F.frame_verify_blob(dir, f9.m3, ulit(parse_uint_string(f9.m4)), berr1)
    val okb1 = buf_len(berr1) = 0 && buf_len(b1) = 36332
    val () = $SBF.stringbuf_free(b1)
    val () = $SBF.stringbuf_free(berr1)
    val berr2 = $SBF.stringbuf_make_nil(64)
    val b2 = $F.frame_verify_blob(dir, f11.m3, ulit(parse_uint_string(f11.m4)), berr2)
    val okb2 = buf_len(berr2) = 0 && buf_len(b2) = 36000
    val () = $SBF.stringbuf_free(b2)
    val () = $SBF.stringbuf_free(berr2)
  in
    check("v1 frame count", n = 12, pass, fail);
    check("v1 tail clean", str_eq(kind, "clean"), pass, fail);
    check("v1 first sha",
      str_eq(f1.sha, "f9c1ed0a3c866f56b200fa7f31c55a3a3d5b6f93f38a99887bd77d91e6ac4b6b"), pass, fail);
    check("v1 last sha",
      str_eq(f12.sha, "28bf3e77a5ffdc4f23e4a70c372537f5a17814eced1e10850b4143be6b103b30"), pass, fail);
    check("v1 blob 9", okb1, pass, fail);
    check("v1 blob 11", okb2, pass, fail)
  end else ();
  let
    val () = $SBF.stringbuf_free(raw)
    val () = $SBF.stringbuf_free(err)
  in
    ()
  end
end

fn repeat_char(ch: string, n: int): string = let
  val sbf = $SBF.stringbuf_make_nil(64)
  var i: int = 0
  val () = while (i < n) {
    val _ = $SBF.stringbuf_insert_string(sbf, ch)
    val () = i := i + 1
  }
in
  sbf_take_string(sbf)
end

fn test_writer_and_truncation(base: string, pass: ref(int), fail: ref(int)): void = let
  val dir = str_cat(base, "-h")
  val log = path_concat(dir, "journal.hlog")
  val genesis = $F.frame_genesis()
  val _ = c_mkdir(dir, 448)
  val err = $SBF.stringbuf_make_nil(64)
  val p1 = $SBF.stringbuf_make_nil(16)
  val _ = $SBF.stringbuf_insert_string(p1, "one")
  val sha1 = $F.frame_append_file(log, "HJNL2", ulit(1), genesis, p1, err)
  val e1 = buf_len(err)
  val () = $SBF.stringbuf_remove_all(err)
  val p2 = $SBF.stringbuf_make_nil(16)
  val _ = $SBF.stringbuf_insert_string(p2, "two")
  val sha2 = $F.frame_append_file(log, "HJNL2", ulit(2), sha1, p2, err)
  val e2 = buf_len(err)
  val () = $SBF.stringbuf_remove_all(err)
  val p3 = $SBF.stringbuf_make_nil(16)
  val _ = $SBF.stringbuf_insert_string(p3, "three")
  val sha3 = $F.frame_append_file(log, "HJNL2", ulit(3), sha2, p3, err)
  val e3 = buf_len(err)
  val () = check("writer frame 1", e1 = 0 && sz2i(string0_length(sha1)) = 64, pass, fail)
  val () = check("writer frame 2", e2 = 0 && sz2i(string0_length(sha2)) = 64, pass, fail)
  val () = check("writer frame 3", e3 = 0 && sz2i(string0_length(sha3)) = 64, pass, fail)
  val raw = $F.frame_read_file(log, err)
  val full = buf_len(raw)
  val pr = $F.frame_parse("HJNL2", raw)
  val f1 = frame_nth(pr.frames, 0)
  val f2 = frame_nth(pr.frames, 1)
  val f3 = frame_nth(pr.frames, 2)
  val d1 = sbf_slice_string(raw, f1.pstart, f1.plen)
  val d2 = sbf_slice_string(raw, f2.pstart, f2.plen)
  val d3 = sbf_slice_string(raw, f3.pstart, f3.plen)
  val () = check("writer frames count", list_len_frames(pr.frames) = 3, pass, fail)
  val () = check("writer tail clean", str_eq($F.frame_tail_kind(pr.tail), "clean"), pass, fail)
  val () = check("writer shas",
    str_eq(f1.sha, sha1) && str_eq(f2.sha, sha2) && str_eq(f3.sha, sha3), pass, fail)
  val () = check("writer payloads",
    str_eq(d1, "one") && str_eq(d2, "two") && str_eq(d3, "three"), pass, fail)
  val step1 = $F.frame_read_one("HJNL2", raw, 0, ulit(1), genesis)
  val next1: int = case step1 of
    | $F.FrameStep_frame(_, next) => next
    | $F.FrameStep_tail(_) => 0
  val step2 = $F.frame_read_one("HJNL2", raw, next1, ulit(2), sha1)
  val next2: int = case step2 of
    | $F.FrameStep_frame(_, next) => next
    | $F.FrameStep_tail(_) => 0
  val step3 = $F.frame_read_one("HJNL2", raw, next2, ulit(3), sha2)
  val next3: int = case step3 of
    | $F.FrameStep_frame(_, next) => next
    | $F.FrameStep_tail(_) => 0
  val suffix = copy_range(raw, next1, g0int_sub_int(full, next1))
  val pr2 = $F.frame_parse_after("HJNL2", suffix, ulit(1), sha1)
  val () = $SBF.stringbuf_free(suffix)
  val () = check("parse_after count", list_len_frames(pr2.frames) = 2, pass, fail)
  val p2f0 = frame_nth(pr2.frames, 0)
  val () = check("parse_after first",
    p2f0.seq = ulit(2) && str_eq(p2f0.sha, sha2), pass, fail)
  val () = check("parse_after tail clean", str_eq($F.frame_tail_kind(pr2.tail), "clean"), pass, fail)
  val bounds = list_cons(0, list_cons(next1, list_cons(next2, list_cons(next3, list_nil ()))))
  var all_ok: bool = true
  var k: int = 0
  val () = while (k <= full) {
    val pre = make_prefix(raw, k)
    val prk = $F.frame_parse("HJNL2", pre)
    val kind = $F.frame_tail_kind(prk.tail)
    val taken = int_of_ulint(prk.taken)
    val fc = list_len_frames(prk.frames)
    val () =
      if contains_int(bounds, k) then let
        val ok = str_eq(kind, "clean") && taken = k &&
                 str_eq($F.frame_tail_detail(prk.tail), "")
      in
        if ok then () else all_ok := false
      end else let
        val want_detail = str_cat("incomplete record at seq ",
          str_cat(int_to_string(fc + 1),
            str_cat(", offset ", int_to_string(taken))))
        val ok = str_eq(kind, "torn") &&
                 int_of_ulint($F.frame_tail_offset(prk.tail)) = taken &&
                 str_eq($F.frame_tail_detail(prk.tail), want_detail)
      in
        if ok then () else all_ok := false
      end
    val () = $SBF.stringbuf_free(pre)
    val () = k := k + 1
  }
  val () = check("every truncation point matches", all_ok, pass, fail)
  val payload_abc = "abc"
  val sha_abc = frame_digest_for(1, genesis, payload_abc)
  val ones = repeat_char("1", 64)
  val zeros = repeat_char("0", 64)
in
  let val r = build_frame_raw("HJNL3", "1", "3", genesis, zeros, "abc", zeros, true) in
    expect_tail("wrong magic", "HJNL2", r, "corrupt", "bad header at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "2", "3", genesis, zeros, "abc", zeros, true) in
    expect_tail("wrong seq", "HJNL2", r, "corrupt", "bad header at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "1", "3", ones, zeros, "abc", zeros, true) in
    expect_tail("wrong prev", "HJNL2", r, "corrupt", "bad header at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "1", "3", genesis, repeat_char("0", 63), "abc", zeros, true) in
    expect_tail("wrong sha length", "HJNL2", r, "corrupt", "bad header at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "1", "3", genesis, repeat_char("z", 64), "abc", zeros, true) in
    expect_tail("wrong sha chars", "HJNL2", r, "corrupt", "bad header at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "1", "x", genesis, zeros, "abc", zeros, true) in
    expect_tail("bad length digit", "HJNL2", r, "corrupt", "bad header at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "1", "999999999999999999999999", genesis, zeros, "abc", zeros, true) in
    expect_tail("bad length parse", "HJNL2", r, "corrupt", "bad length at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "1", "18446744073709551615", genesis, zeros, "abc", zeros, true) in
    expect_tail("length overflow", "HJNL2", r, "corrupt", "length overflow at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "1", "1000", genesis, zeros, "abc", zeros, true) in
    expect_tail("length contradicts trailer", "HJNL2", r, "corrupt",
      "length contradicts a complete trailer at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "1", "3", genesis, sha_abc, "abd", sha_abc, false) in
    expect_tail("damaged before unfinished trailer", "HJNL2", r, "corrupt",
      "damaged record before an unfinished trailer at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "1", "3", genesis, sha_abc, "abc", zeros, true) in
    expect_tail("trailer mismatch", "HJNL2", r, "corrupt",
      "trailer mismatch at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "1", "3", genesis, zeros, "abc", zeros, true) in
    expect_tail("sha mismatch", "HJNL2", r, "corrupt",
      "SHA-256 mismatch at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let val r = build_frame_raw("HJNL2", "1", "3", genesis, sha_abc, "abd", sha_abc, true) in
    expect_tail("byte flip payload", "HJNL2", r, "corrupt",
      "SHA-256 mismatch at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let
    val r = $SBF.stringbuf_make_nil(128)
    val _ = $SBF.stringbuf_insert_string(r, "HJNL2 1 3 ")
    val _ = $SBF.stringbuf_insert_string(r, genesis)
    val _ = $SBF.stringbuf_insert_string(r, " ")
    val _ = $SBF.stringbuf_insert_string(r, zeros)
  in
    expect_tail("missing newline header", "HJNL2", r, "torn",
      "incomplete record at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let
    val r = $SBF.stringbuf_make_nil(64)
    val _ = $SBF.stringbuf_insert_string(r, "XYZ")
  in
    expect_tail("malformed no newline", "HJNL2", r, "corrupt",
      "malformed header at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let
    val r = $SBF.stringbuf_make_nil(128)
    val _ = $SBF.stringbuf_insert_string(r, "HJNL2 1 3 ")
    val _ = $SBF.stringbuf_insert_string(r, genesis)
    val _ = $SBF.stringbuf_insert_string(r, " ")
    val () = sbf_put_byte(r, 255)
    val _ = $SBF.stringbuf_insert_string(r, "\n")
  in
    expect_tail("non-UTF-8 header", "HJNL2", r, "corrupt",
      "non-UTF-8 header at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let
    val r = $SBF.stringbuf_make_nil(128)
    val _ = $SBF.stringbuf_insert_string(r, "HJNL2 1 3 ")
    val _ = $SBF.stringbuf_insert_string(r, genesis)
    val _ = $SBF.stringbuf_insert_string(r, " ")
    val () = sbf_put_byte(r, 1)
    val _ = $SBF.stringbuf_insert_string(r, "\n")
  in
    expect_tail("control header", "HJNL2", r, "corrupt",
      "bad header at seq 1, offset 0", pass, fail);
    $SBF.stringbuf_free(r)
  end;
  let
    val () = $SBF.stringbuf_free(raw)
    val () = $SBF.stringbuf_free(err)
  in
    ()
  end
end

fn prepare_records(base: string): void = let
  val openp = str_cat(base, "-open.json")
  val sayp = str_cat(base, "-say.json")
  val bigp = str_cat(base, "-big.json")
  val noatp = str_cat(base, "-noat.json")
  val openrec = "{\"at\":100,\"kind\":\"open\",\"thread\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\"renderer\":1,\"unix_ms\":100}"
  val sayrec = "{\"at\":101,\"kind\":\"say\",\"text\":\"hi\"}"
  val noatrec = "{\"kind\":\"say\",\"text\":\"no at\"}"
  val bigs = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(bigs, "{\"at\":123,\"kind\":\"say\",\"text\":\"")
  var i: int = 0
  val () = while (i < 33000) {
    val _ = $SBF.stringbuf_insert_char(bigs, 'a')
    val () = i := i + 1
  }
  val _ = $SBF.stringbuf_insert_string(bigs, "\"}")
  val bigrec = sbf_take_string(bigs)
  val _ = write_text_file(openp, openrec)
  val _ = write_text_file(sayp, sayrec)
  val _ = write_text_file(bigp, bigrec)
  val _ = write_text_file(noatp, noatrec)
in
  ()
end

fn test_blob_and_append(base: string, pass: ref(int), fail: ref(int)): void = let
  val openp = str_cat(base, "-open.json")
  val sayp = str_cat(base, "-say.json")
  val bigp = str_cat(base, "-big.json")
  val noatp = str_cat(base, "-noat.json")
  val bigrec = read_file_string(bigp)
  val openrec = read_file_string(openp)
  val sayrec = read_file_string(sayp)
  val blobdir = str_cat(base, "-blob")
  val faildir = str_cat(base, "-fail")
  val noatdir = str_cat(base, "-noat")
  val lockdir = str_cat(base, "-lock")
  val r1 = $J.journal_append_file(blobdir, openp)
  val r2 = $J.journal_append_file(blobdir, sayp)
  val r3 = $J.journal_append_file(blobdir, bigp)
  val () = check("append small records", r1 = 0 && r2 = 0 && r3 = 0, pass, fail)
  val log = path_concat(blobdir, "journal.hlog")
  val err = $SBF.stringbuf_make_nil(64)
  val raw = $F.frame_read_file(log, err)
  val pr = $F.frame_parse("HJNL2", raw)
  val f1 = frame_nth(pr.frames, 0)
  val f2 = frame_nth(pr.frames, 1)
  val f3 = frame_nth(pr.frames, 2)
  val p1 = sbf_slice_string(raw, f1.pstart, f1.plen)
  val p2 = sbf_slice_string(raw, f2.pstart, f2.plen)
  val p3 = sbf_slice_string(raw, f3.pstart, f3.plen)
  val bigsha = $SHA.sha256_hex_string(bigrec)
  val blobpath = path_concat(path_concat(blobdir, "blobs"), bigsha)
  val expected_ref = str_cat("{\"blob\":\"",
    str_cat(bigsha, str_cat("\",\"len\":",
      str_cat(int_to_string(sz2i(string0_length(bigrec))), "}"))))
  val () = check("append frame count", list_len_frames(pr.frames) = 3, pass, fail)
  val () = check("append tail clean", str_eq($F.frame_tail_kind(pr.tail), "clean"), pass, fail)
  val () = check("inline payloads", str_eq(p1, openrec) && str_eq(p2, sayrec), pass, fail)
  val () = check("blob ref payload", str_eq(p3, expected_ref), pass, fail)
  val () = check("blob file exists", test_file_exists(blobpath), pass, fail)
  val () = check("blob file size", file_size(blobpath) = sz2i(string0_length(bigrec)), pass, fail)
  val () = check("blob file content", str_eq(read_file_string(blobpath), bigrec), pass, fail)
  val () = $SBF.stringbuf_free(raw)
  val () = $SBF.stringbuf_free(err)
  val outp = str_cat(base, "-stream.ipc")
  val opt = fileref_open_opt(outp, file_mode_w)
  val () = case opt of
    | ~Some_vt(f) => let
        val rc = $J.journal_stream_dir(blobdir, f)
        val _ = c_fflush(f)
        val () = fileref_close(f)
        val s = read_file_string(outp)
      in
        check("stream rc", rc = 0, pass, fail);
        check("stream magic", str_starts(s, "SKIPC1\n"), pass, fail);
        check("stream frames", str_contains(s, "F 1 100 ") && str_contains(s, "F 2 101 ") &&
              str_contains(s, "F 3 123 "), pass, fail);
        check("stream tail clean", str_contains(s, "T clean 0"), pass, fail);
        check("stream end", str_contains(s, "\nZ\n") && ~(str_contains(s, "\nX ")), pass, fail)
      end
    | ~None_vt() => check("stream open", false, pass, fail)
  val _ = c_unlink(blobpath)
  val outp2 = str_cat(base, "-dangling.ipc")
  val opt2 = fileref_open_opt(outp2, file_mode_w)
  val () = case opt2 of
    | ~Some_vt(f) => let
        val rc = $J.journal_stream_dir(blobdir, f)
        val _ = c_fflush(f)
        val () = fileref_close(f)
        val s = read_file_string(outp2)
      in
        check("dangling blob corrupt tail", rc = 0 && str_starts(s, "SKIPC1\nF 1 ") &&
              str_contains(s, "F 2 ") && str_contains(s, "T corrupt ") &&
              str_contains(s, "\nZ\n") && ~(str_contains(s, "\nX ")), pass, fail)
      end
    | ~None_vt() => check("dangling open", false, pass, fail)
  val _ = write_text_file(blobpath, "")
  val outp3 = str_cat(base, "-mismatch.ipc")
  val opt3 = fileref_open_opt(outp3, file_mode_w)
  val () = case opt3 of
    | ~Some_vt(f) => let
        val rc = $J.journal_stream_dir(blobdir, f)
        val _ = c_fflush(f)
        val () = fileref_close(f)
        val s = read_file_string(outp3)
      in
        check("mismatched blob corrupt tail", rc = 0 && str_starts(s, "SKIPC1\nF 1 ") &&
              str_contains(s, "F 2 ") && str_contains(s, "T corrupt ") &&
              str_contains(s, "\nZ\n") && ~(str_contains(s, "\nX ")), pass, fail)
      end
    | ~None_vt() => check("mismatch open", false, pass, fail)
  val a1 = $J.journal_append_file(faildir, openp)
  val flog = path_concat(faildir, "journal.hlog")
  val before = file_size(flog)
  val blobs_file = path_concat(faildir, "blobs")
  val _ = write_text_file(blobs_file, "not a directory")
  val a2 = $J.journal_append_file(faildir, bigp)
  val after = file_size(flog)
  val () = check("failed blob append", a1 = 0 && a2 != 0 && before = after, pass, fail)
  val a3 = $J.journal_append_file(noatdir, noatp)
  val nlog = path_concat(noatdir, "journal.hlog")
  val nerr = $SBF.stringbuf_make_nil(64)
  val nraw = $F.frame_read_file(nlog, nerr)
  val npr = $F.frame_parse("HJNL2", nraw)
  val nf1 = frame_nth(npr.frames, 0)
  val np = sbf_slice_string(nraw, nf1.pstart, nf1.plen)
  val outp4 = str_cat(base, "-noat.ipc")
  val opt4 = fileref_open_opt(outp4, file_mode_w)
  val () = check("append no-at", a3 = 0 && str_starts(np, "{\"at\":") &&
        str_contains(np, "\"kind\":\"say\""), pass, fail)
  val () = case opt4 of
    | ~Some_vt(f) => let
        val rc = $J.journal_stream_dir(noatdir, f)
        val _ = c_fflush(f)
        val () = fileref_close(f)
        val s = read_file_string(outp4)
      in
        check("stream no-at timestamp", rc = 0 && ~(str_contains(s, "F 1 - ")), pass, fail)
      end
    | ~None_vt() => check("no-at stream open", false, pass, fail)
  val () = $SBF.stringbuf_free(nraw)
  val () = $SBF.stringbuf_free(nerr)
  val l1 = $J.journal_append_file(lockdir, openp)
  val lockpath = path_concat(lockdir, "writer.lock")
  val opt5 = fileref_open_opt(lockpath, file_mode_aa)
  val () = check("lock dir created", l1 = 0, pass, fail)
  val () = case opt5 of
    | ~Some_vt(f) => let
        val fd = c_fileno(f)
        val frc = c_flock(fd, LOCK_EX_NB)
        val blocked = $J.journal_append_file(lockdir, sayp)
        val () = fileref_close(f)
        val released = $J.journal_append_file(lockdir, sayp)
      in
        check("lock contention", frc = 0 && blocked != 0 && released = 0, pass, fail)
      end
    | ~None_vt() => check("lock open", false, pass, fail)
in
  ()
end

fn test_recovery(base: string, pass: ref(int), fail: ref(int)): void = let
  val openp = str_cat(base, "-open.json")
  val sayp = str_cat(base, "-say.json")
  val torndir = str_cat(base, "-torn")
  val corruptdir = str_cat(base, "-corrupt")
  val t1 = $J.journal_append_file(torndir, openp)
  val t2 = $J.journal_append_file(torndir, sayp)
  val () = check("torn setup", t1 = 0 && t2 = 0, pass, fail)
  val jpath = path_concat(torndir, "journal.hlog")
  val err = $SBF.stringbuf_make_nil(64)
  val raw = $F.frame_read_file(jpath, err)
  val original = buf_len(raw)
  val () = $SBF.stringbuf_free(raw)
  val partial = "HJNL2 3 5 "
  val _ = append_text_file(jpath, partial)
  val truncated = file_size(jpath)
  val tstream = str_cat(base, "-torn.ipc")
  val topt = fileref_open_opt(tstream, file_mode_w)
  val () = case topt of
    | ~Some_vt(f) => let
        val src = $J.journal_stream_dir(torndir, f)
        val _ = c_fflush(f)
        val () = fileref_close(f)
        val ts = read_file_string(tstream)
      in
        check("stream torn prefix", src = 0 && str_starts(ts, "SKIPC1\nF 1 100 ") &&
          str_contains(ts, "\nF 2 101 ") && str_contains(ts, "T torn ") &&
          str_contains(ts, "\nZ\n") && ~(str_contains(ts, "\nX ")), pass, fail)
      end
    | ~None_vt() => check("torn stream open", false, pass, fail)
  val rc = $J.journal_recover_dir(torndir)
  val after = file_size(jpath)
  val () = check("torn recovery", truncated = original + 10 && rc = 0 && after = original, pass, fail)
  val raw2 = $F.frame_read_file(jpath, err)
  val pr = $F.frame_parse("HJNL2", raw2)
  val () = check("torn recovery clean",
    str_eq($F.frame_tail_kind(pr.tail), "clean") && list_len_frames(pr.frames) = 2, pass, fail)
  val () = $SBF.stringbuf_free(raw2)
  val () = $SBF.stringbuf_free(err)
  val c1 = $J.journal_append_file(corruptdir, openp)
  val cpath = path_concat(corruptdir, "journal.hlog")
  val cerr = $SBF.stringbuf_make_nil(64)
  val craw = $F.frame_read_file(cpath, cerr)
  val cpr = $F.frame_parse("HJNL2", craw)
  val cf1 = frame_nth(cpr.frames, 0)
  val cn = buf_len(craw)
  val modified = $SBF.stringbuf_make_nil(64)
  var i: int = 0
  val () = while (i < cn) {
    val b = if i = cf1.pstart + 1 then 88 else $SBF.stringbuf_get_at(craw, sz_of(i))
    val () = sbf_put_byte(modified, b)
    val () = i := i + 1
  }
  val corrupt_text = sbf_to_string_copy(modified)
  val _ = write_text_file(cpath, corrupt_text)
  val () = $SBF.stringbuf_free(modified)
  val () = $SBF.stringbuf_free(craw)
  val cstream = str_cat(base, "-corrupt.ipc")
  val copt = fileref_open_opt(cstream, file_mode_w)
  val () = case copt of
    | ~Some_vt(f) => let
        val src = $J.journal_stream_dir(corruptdir, f)
        val _ = c_fflush(f)
        val () = fileref_close(f)
        val cs = read_file_string(cstream)
      in
        check("stream corrupt tail", src = 0 && str_starts(cs, "SKIPC1\n") &&
          str_contains(cs, "T corrupt 0 ") && str_contains(cs, "\nZ\n") &&
          ~(str_contains(cs, "\nX ")), pass, fail)
      end
    | ~None_vt() => check("corrupt stream open", false, pass, fail)
  val crc = $J.journal_recover_dir(corruptdir)
  val after_text = read_file_string(cpath)
  val () = check("corrupt recovery refused", c1 = 0 && crc != 0 && str_eq(corrupt_text, after_text),
    pass, fail)
  val () = $SBF.stringbuf_free(cerr)
in
  ()
end

implement main0 () = let
  val pass = ref_make_elt<int>(0)
  val fail = ref_make_elt<int>(0)
  val base = str_cat("/tmp/skein-ats-storage-test-", int_to_string(c_getpid()))
  val _ = c_mkdir(base, 448)
  val _ = prepare_records(base)
  val () = test_sha(pass, fail)
  val () = test_v1(pass, fail)
  val () = test_writer_and_truncation(base, pass, fail)
  val () = test_blob_and_append(base, pass, fail)
  val () = test_recovery(base, pass, fail)
  val p = ref_get_elt(pass)
  val f = ref_get_elt(fail)
  val () = println!("storage_test: ", p, " passed, ", f, " failed")
  val cmd = str_cat("rm -rf ", base)
  val _ = c_system(cmd)
in
  c_exit(if f = 0 then 0 else 1)
end
